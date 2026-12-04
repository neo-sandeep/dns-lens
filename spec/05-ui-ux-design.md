# 05 — UI/UX Design Specification

## 1. Design intent

Create a modern, minimalist desktop utility that feels calm, precise and trustworthy. It should be information-dense enough for DNS analysis but approachable to non-specialists.

The user will supply dashboard and typography inspiration. Those references are authoritative inputs for visual direction, but they must be interpreted rather than copied. Do not invent a competing visual identity before reviewing them.

## 2. Visual direction

Desired qualities:
- restrained and minimal;
- clear hierarchy;
- excellent typography;
- consistent spacing;
- subtle surfaces and borders;
- restrained accent color;
- precise tables and charts;
- purposeful micro-interactions;
- no unnecessary decoration.

Avoid:
- excessive gradients and glass effects;
- oversized hero sections inside a utility app;
- too many cards;
- decorative charts with no useful data;
- dense technical jargon on first view;
- excessive animations;
- inconsistent radii, shadows or spacing;
- color-only status communication.

## 3. Reference integration process

When the user adds references (kept outside this repository; see spec 06):
1. Inspect every supplied image.
2. Identify layout, hierarchy, typography, spacing, color, density, borders, chart and interaction patterns.
3. Separate principles to adopt from details that should not be copied.
4. Record the observations alongside the references.
5. Propose a coherent DNS Lens design system.
6. Ask for approval before locking visual tokens if the references are ambiguous or contradictory.

Do not select a final font or color palette until typography and dashboard references have been reviewed.

## 4. App information architecture

Proposed primary navigation:
- Overview
- DNS History
- Live Monitor
- Analytics
- Sources
- Settings

Use "Sources" in the MVP unless true device-level attribution exists. A later release may introduce a Devices section when its data model supports it.

## 5. Overview layout

The overview should answer:
- Is the source available?
- When was the last event received?
- How much data is stored?
- Which domains are most frequently observed?
- How has activity changed over the selected period?

Suggested hierarchy:
1. Page title and date-range control.
2. Source status and last-event summary.
3. A small number of meaningful summary metrics.
4. Activity-over-time visualization.
5. Top observed domains.
6. Recent DNS events.

Avoid filling the page with redundant metric cards.

## 6. DNS History layout

- Search should be prominent.
- Filters should be compact and discoverable.
- Table should prioritize domain and timestamp.
- Query type, source and response status appear only when supported.
- Record detail should be accessible without navigating away unnecessarily.
- Large datasets must not render all rows at once.

## 7. Live Monitor layout

- Strong but restrained status indicator.
- Clear source identity.
- Last event time.
- Pause display and stop collection must be distinct actions.
- Feed rows should be readable and stable.
- No fake pulse or live badge when collection is not active.

## 8. Analytics layout

- Use charts only when they answer a question.
- Label units, time range and aggregation.
- Provide text summaries or tables where charts are inaccessible.
- Do not imply device attribution or complete coverage without evidence.

## 9. Components and states

Define reusable components for:
- App shell and sidebar.
- Page header.
- Status indicator.
- Metric summary.
- Search and filter controls.
- Data table.
- Record detail panel.
- Chart container.
- Empty state.
- Error state.
- Loading state.
- Confirmation dialog.
- Toast/notification.
- Source setup panel.

Each data-driven component must support loading, empty, populated and error states as applicable.

## 10. Interaction rules

- All buttons must perform their labelled action.
- Destructive actions require confirmation.
- Focus states must be visible.
- Keyboard navigation must work.
- Motion should be subtle and respect reduced-motion preferences where supported.
- Do not use hover as the only way to expose important functionality.
- Do not use color as the sole status signal.

## 11. Typography and tokens

References were reviewed on 2026-11-28. The approved tokens live in `06-design-inspirations.md` (canonical) and must be implemented in one central token stylesheet. They cover:
- font family and fallback;
- type scale;
- font weights;
- line heights;
- spacing scale;
- border widths;
- corner radii;
- surface/background levels;
- text hierarchy;
- accent and semantic colors;
- focus ring;
- chart palette.

Store tokens centrally. Avoid one-off values scattered across components.

## 12. Responsive behavior

Although this is a desktop app, support:
- narrow window widths;
- resizing;
- appropriate table overflow;
- sidebar collapse or compact mode if useful;
- dialogs that fit the available window.

Do not design only for a single screenshot size.

## 13. Accessibility

- Meet practical WCAG contrast expectations.
- Provide accessible labels.
- Support keyboard focus and operation.
- Use semantic headings and controls.
- Provide non-color status cues.
- Ensure charts have text alternatives or accessible summaries.

## 14. Visual QA

At each UI milestone:
- capture screenshots at normal and narrow desktop widths;
- inspect alignment, spacing and clipping;
- compare with approved references;
- check dark and light themes;
- verify every visible control;
- verify real data states, not only ideal populated states.

The supplied references and approved design tokens must be recorded in `06-design-inspirations.md` and the reference analysis.
