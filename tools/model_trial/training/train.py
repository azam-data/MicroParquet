"""Trains a small model on lessons.jsonl, and writes the trained model out.

python3 train.py train <model folder> <lessons folder> <save folder> [--minutes 150] [--most 0]
python3 train.py merge <model folder> <save folder> <out folder>

Training stops and carries on: a save is written every few minutes, and the same command goes on from the last one. The number
of examples is fixed at the start, from the measured speed and --minutes, so a run that was cut off ends where it was meant to.
"""
import argparse
import json
import math
import os
import random
import shutil
import sys
import time
from pathlib import Path

import torch

RANK = 16
RATE = 2e-4
GROUP = 4  # examples before each change of the weights
LONGEST = 3500  # tokens; a longer example is left out
SAVE_EVERY = 8 * 60  # seconds
WARM = 20  # changes over which the rate climbs
# the layers a small part is added to: both kinds of attention and the plain layers
PLACES = ["q_proj", "k_proj", "v_proj", "o_proj", "in_proj_qkv", "in_proj_z", "out_proj", "gate_proj", "up_proj", "down_proj"]
START = "<|im_start|>assistant\n<think>\n\n</think>\n\n"
END = "<|im_end|>"


def say(*x):
    print(*x, flush=True)


def read_tools(folder):
    """The tools in the order llama-server writes them, so that the model reads in training exactly what it reads in use."""
    tools = json.loads((Path(folder) / "tools.json").read_text(encoding="utf-8"))
    return [{"type": t["type"], "function": {k: t["function"][k] for k in ("name", "description", "parameters")}} for t in tools]


def lesson_text(tokenizer, tools, messages):
    plain = [{k: v for k, v in m.items() if k != "learn"} for m in messages]
    return tokenizer.apply_chat_template(plain, tools=tools, tokenize=False, enable_thinking=False)


def encode(tokenizer, tools, messages):
    """The tokens of a conversation, and which of them the model must learn to write: its own turns, less a shown mistake."""
    text = lesson_text(tokenizer, tools, messages)
    turns = [m["learn"] for m in messages if m["role"] == "assistant"]
    spans, at = [], 0
    for learn in turns:
        a = text.index(START, at) + len(START)
        b = text.index(END, a) + len(END)
        if learn:
            spans.append((a, b))
        at = b
    if START in text[at:]:
        raise ValueError("A conversation has more turns than expected.")
    out = tokenizer(text, add_special_tokens=False, return_offsets_mapping=True)
    ids = out["input_ids"]
    learn = [any(a <= s and e <= b and e > s for a, b in spans) for s, e in out["offset_mapping"]]
    return ids, learn


def load(folder, dtype, device):
    from transformers import Qwen3_5ForCausalLM

    model, notes = Qwen3_5ForCausalLM.from_pretrained(folder, dtype=dtype, output_loading_info=True, device_map={"": device})
    if notes["missing_keys"]:  # weights left at random would train without a word and give nonsense
        raise SystemExit(f"Parts of the model did not load: {sorted(notes['missing_keys'])[:5]}")
    return model


def lora(model):
    from peft import LoraConfig, get_peft_model

    for p in model.parameters():
        p.requires_grad_(False)
    model = get_peft_model(model, LoraConfig(r=RANK, lora_alpha=RANK * 2, lora_dropout=0.0, target_modules=PLACES, task_type="CAUSAL_LM"))
    for p in model.parameters():
        if p.requires_grad:
            p.data = p.data.float()
    return model


def loss_of(model, ids, learn, device):
    """Words are scored only where the model writes: scoring all of them would not fit the card."""
    x = torch.tensor([ids], device=device)
    core = model.get_base_model()
    hidden = core.model(input_ids=x, use_cache=False).last_hidden_state[0]
    at = torch.tensor([i - 1 for i, l in enumerate(learn) if l], device=device)
    scores = core.lm_head(hidden[at]).float()
    return torch.nn.functional.cross_entropy(scores, x[0][at + 1])


def write_state(save, model, opt, scaler, state):
    """Into a new folder that then takes the old one's place, so a cut in the middle never leaves half a save."""
    from peft import get_peft_model_state_dict

    new, old = save / "state-new", save / "state"
    shutil.rmtree(new, ignore_errors=True)
    new.mkdir(parents=True)
    torch.save({k: v.cpu() for k, v in get_peft_model_state_dict(model).items()}, new / "lora.pt")
    torch.save({"opt": opt.state_dict(), "scaler": scaler.state_dict()}, new / "opt.pt")
    (new / "state.json").write_text(json.dumps(state))
    shutil.rmtree(old, ignore_errors=True)
    new.rename(old)


def read_state(save):
    for name in ("state", "state-new"):  # state-new alone is whole only if the old one was already taken away
        f = save / name / "state.json"
        if f.exists():
            return save / name, json.loads(f.read_text())
    return None, None


def average_loss(model, examples, device):
    model.eval()
    total = 0.0
    with torch.no_grad():
        for ids, learn in examples:
            total += loss_of(model, ids, learn, device).item()
    model.train()
    return total / max(1, len(examples))


def train(a):
    from peft import set_peft_model_state_dict
    from transformers import AutoTokenizer

    save = Path(a.save)
    save.mkdir(parents=True, exist_ok=True)
    where, state = read_state(save)
    if state and state["done"] >= state["total"]:
        say(f"Training is finished already: {state['done']} examples.")
        return
    tokenizer = AutoTokenizer.from_pretrained(a.model)
    tools = read_tools(a.lessons)
    lines = (Path(a.lessons) / "lessons.jsonl").read_text(encoding="utf-8").splitlines()
    examples = [encode(tokenizer, tools, json.loads(l)["messages"]) for l in lines]
    long = sum(len(e[0]) > LONGEST for e in examples)
    examples = [e for e in examples if len(e[0]) <= LONGEST]
    random.Random(7).shuffle(examples)
    checked, examples = examples[: a.check], examples[a.check :]
    if a.most:
        examples = examples[: a.most]
    say(f"{len(examples)} examples to learn from, {len(checked)} kept for checking, {long} too long.")
    if state and state["examples"] != len(examples):
        raise SystemExit("The examples are not the ones this training began with. Use a new folder.")

    cuda = torch.cuda.is_available()
    device = "cuda" if cuda else "cpu"
    # The model's own weights stay in half precision and the new ones in full. The library works out the parts that need full
    # precision that way itself, so no autocast: it would cut those parts back to half.
    # Half precision on the card; a card that gives broken numbers with it uses the other kind, which is slower on older cards
    kind = (state or {}).get("kind") or ("fp16" if cuda else "bf16")
    while True:
        dtype = torch.float16 if kind == "fp16" else torch.bfloat16
        torch.manual_seed(7)
        model = lora(load(a.model, dtype, device))
        model.activation_checkpointing_enable()
        model.train()

        if state:
            break
        first = average_loss(model, checked, device)
        if math.isfinite(first):
            say(f"Before training: {first:.3f} (the lower, the closer to the right answers).")
            break
        if kind == "bf16":
            raise SystemExit("This card gives broken numbers with this model. Send the lines above.")
        say("Half precision gives broken numbers on this card. Trying the slower kind.")
        kind = "bf16"
        del model
        if cuda:
            torch.cuda.empty_cache()

    parts = [p for p in model.parameters() if p.requires_grad]
    say(f"{sum(p.numel() for p in parts) / 1e6:.1f} million new weights, in {kind}.")
    opt = torch.optim.AdamW(parts, lr=RATE, weight_decay=0.0)
    scaler = torch.amp.GradScaler(device, enabled=kind == "fp16" and cuda, init_scale=1024.0)
    if state:
        set_peft_model_state_dict(model, torch.load(where / "lora.pt", weights_only=True))
        kept = torch.load(where / "opt.pt", weights_only=True)
        opt.load_state_dict(kept["opt"])
        scaler.load_state_dict(kept["scaler"])
        say(f"Going on from example {state['done']} of {state['total']}.")
    else:
        state = {"done": 0, "total": 0, "examples": len(examples), "kind": kind, "first": first, "log": []}

    began, last_save, timed, at_start = time.time(), time.time(), None, state["done"]
    recent, skipped = [], 0
    while state["total"] == 0 or state["done"] < state["total"]:
        group = examples[state["done"] : state["done"] + GROUP]
        if not group:
            break
        n = state["done"] // GROUP
        whole = max(1, (state["total"] or len(examples)) // GROUP)
        rate = RATE * min(1.0, (n + 1) / WARM) * (0.1 + 0.9 * 0.5 * (1 + math.cos(math.pi * min(1.0, n / whole))))
        for g in opt.param_groups:
            g["lr"] = rate
        for ids, learn in group:
            try:
                loss = loss_of(model, ids, learn, device)
                scaler.scale(loss / len(group)).backward()
                recent.append(loss.item())
            except torch.OutOfMemoryError:
                loss = None
                torch.cuda.empty_cache()
                state["too_big"] = state.get("too_big", 0) + 1
                say(f"An example of {len(ids)} tokens did not fit the card and is left out.")
                if state["too_big"] > 40:
                    raise SystemExit("Too many examples do not fit the card. Send the lines above.")
        scaler.unscale_(opt)
        size = torch.nn.utils.clip_grad_norm_(parts, 1.0)
        if scaler.is_enabled():
            scaler.step(opt)  # leaves the weights alone when a number overflowed
            scaler.update()
        elif torch.isfinite(size):
            opt.step()
        skipped = skipped + 1 if not torch.isfinite(size) else 0
        opt.zero_grad(set_to_none=True)
        if skipped >= 25:
            raise SystemExit("The numbers keep overflowing, so nothing is learnt. Send the lines above.")
        state["done"] += len(group)
        here = state["done"] - at_start
        if here == 2 * GROUP:
            timed = time.time()  # the first steps are slow and say nothing about the rest
        if state["total"] == 0 and here == 12 * GROUP:
            each = (time.time() - timed) / (10 * GROUP)
            state["total"] = min(len(examples), max(GROUP * 25, int(a.minutes * 60 / each) // GROUP * GROUP))
            say(f"{each:.1f} seconds an example, so {state['total']} examples in about {state['total'] * each / 60:.0f} minutes.")
            if cuda:
                say(f"The card's memory in use at most: {torch.cuda.max_memory_allocated() / 2**30:.1f} GB.")
        if here % (25 * GROUP) == 0:
            mean = sum(recent) / max(1, len(recent))
            recent = []
            state["log"].append([state["done"], round(mean, 4)])
            left = (state["total"] - state["done"]) * (time.time() - timed) / (here - 2 * GROUP) / 60
            say(f"{state['done']} of {state['total']}: {mean:.3f}, about {left:.0f} minutes left.")
        if time.time() - last_save > SAVE_EVERY:
            write_state(save, model, opt, scaler, state)
            last_save = time.time()
    state["total"] = state["done"]
    state["last"] = average_loss(model, checked, device)
    write_state(save, model, opt, scaler, state)
    say(f"Trained on {state['done']} examples in this session's {(time.time() - began) / 60:.0f} minutes. Before {state['first']:.3f}, now {state['last']:.3f}.")


def merge(a):
    from peft import set_peft_model_state_dict
    from transformers import AutoTokenizer

    where, state = read_state(Path(a.save))
    if not state:
        raise SystemExit("There is no training to write out.")
    device = "cuda" if torch.cuda.is_available() else "cpu"
    model = lora(load(a.model, torch.float16 if device == "cuda" else torch.bfloat16, device))
    set_peft_model_state_dict(model, torch.load(where / "lora.pt", weights_only=True))
    model = model.merge_and_unload()
    model.save_pretrained(a.out, max_shard_size="2GB")
    AutoTokenizer.from_pretrained(a.model).save_pretrained(a.out)
    for name in ("tokenizer.json", "tokenizer_config.json", "vocab.json", "merges.txt", "chat_template.jinja"):
        if os.path.exists(os.path.join(a.model, name)):  # the model's own files, not the library's version of them
            shutil.copy(os.path.join(a.model, name), a.out)
    say("Written.")


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    s = p.add_subparsers(dest="job", required=True)
    t = s.add_parser("train")
    t.add_argument("model")
    t.add_argument("lessons")
    t.add_argument("save")
    t.add_argument("--minutes", type=float, default=150)
    t.add_argument("--most", type=int, default=0)
    t.add_argument("--check", type=int, default=40)
    m = s.add_parser("merge")
    m.add_argument("model")
    m.add_argument("save")
    m.add_argument("out")
    a = p.parse_args()
    from transformers.utils import logging

    logging.set_verbosity_error()  # its notes are about speed-ups this card can't use
    logging.disable_progress_bar()
    sys.exit({"train": train, "merge": merge}[a.job](a))
