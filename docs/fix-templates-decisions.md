# Fix: dashboard Templates showed "added" but no page

- Cause: the Templates menu pushed the page onto `project.dashboard`; the frame then wrote its own copy back (`settle_dashboard_edit`), overwriting it.
- Fix: push onto the frame's copy, as "Add page" does. The page now has its own id and is a Free page, so the slot places are used (a Grid page ignores them).
- Test: `a_dashboard_template_adds_a_free_page_with_its_slots_and_keeps_it` (fails without the fix).
