# Profile and experience levels

Three levels (Basic, Intermediate, Full) change what shows up first and how the app explains
things, based on a short welcome questionnaire. They live in Settings › **Profile**, in the
"Mode" selector at the bottom of the menu, in the route `#/boas-vindas` and in the `profile.*`
commands (core in `crates/treasury-core/src/profile`, interface in
`apps/desktop/src/features/profile` and `apps/desktop/src/design/level.tsx`).

The goal is for the app to serve both someone who has never tracked an expense and someone who follows a portfolio
and taxes: **simple by default for those who need it, complete one click away for everyone**. No
feature is removed at any level; the level only changes what shows up first and how the app explains it.

The Basic level is the app's basic mode. The identifiers in the code and in the vault are
`iniciante`, `intermediario` and `avancado`; the names shown were Beginner, Intermediate and
Advanced until 1.2.0.

## Welcome

A new vault, empty and without a profile: the app opens the welcome before any screen, with two
clear exits:

- **"I want to tailor the app to me"**: 7 multiple-choice questions (one per screen, with a
  progress bar, a back button and "Skip this question").
- **"I know what I want: use the full interface"**: full mode right away, with no questions.

Vaults that already had data before the profile existed stay at **Full**, with no questionnaire
(`source = padrao`). The questionnaire can be redone in Settings › Profile.

### Questions and scoring

Each option is worth 0 (basic) to 2 (full); the level comes from the average of the answered
questions (for the goals question, the average of the options checked): below 0.8, **Basic**;
below 1.5, **Intermediate**; otherwise, **Full**. With no scored answer,
Intermediate. The raw answers are stored (`answers`).

| Question | Options (points) |
|---|---|
| How comfortable you feel managing money | not at all (0) · so-so (0.7) · quite (1.4) · very (2) |
| Whether you already track spending | never (0) · sometimes (0.5) · spreadsheet or app (1.3) · in detail (2) |
| Goal right now (several) | where it goes (0) · emergency fund (0.4) · debts (0.8) · a goal (1) · get organized (1.5) · invest (2) |
| Emergency fund | don't know what it is (0) · don't have one (0.5) · have a little (1) · have enough (2) |
| Main income | fixed · variable · government benefits · mixed · prefer not to say (no points: it only adjusts the tips) |
| Terms like CDI and compound interest | I get lost (0) · so-so (1) · I understand well (2) |
| How the app should talk | very simple (0) · balanced (1) · technical (2) — becomes the **tone** |

## Each member's profile

Each family member can take their own questionnaire ("By family member" box on the
Dashboard, or Settings › Profile with the member chosen in "View as"). Until they do, the family
profile applies. In a member's view, the interface uses their level and the agent talks to them in
their tone ([members.md](members.md)).

## What changes by level

- **Dashboard**
  - **Basic:** What came in, what went out and what was left (in sentences), emergency fund goal with a progress bar, where the money went, tip of the day, shortcuts "Record an expense" and "Record income"
  - **Intermediate:** Month summary + cash flow, budget, categories, due dates and financial health
  - **Full:** Full dashboard
- **Menu**
  - **Basic:** The screens with no minimum level (Dashboard, Family, Accounts, Transactions, Budget, Consumption, Debts, Agent, Settings, Calculators); the rest under "More screens"
  - **Intermediate:** + Reports; Portfolio, Assets, Market and Taxes under "More screens"
  - **Full:** Everything
- **Inside the screens** (Transactions and Accounts so far; the other screens follow)
  - **Tabs:** each tab declares its level. Below it, the tab waits under "More", at the end of
    the bar. Transactions at Basic shows Transactions, Recurrences and Imports; an account shows
    its transactions (and a card its bills).
  - **Forms:** below Full, the new transaction asks for type, account, date, description, amount
    and category, and the new account for name, type, bank and balance. The other fields are
    under "More options", which starts open when the record being edited already uses one.
  - **Filters and actions:** at Basic, the transaction list shows search, period, accounts and
    categories ("More filters" has the rest) and the buttons New transaction and Import ("More
    actions" has Transfer and Exchange).
  - **Columns:** a column above the level starts hidden and stays in the column picker (Member
    and Status in the transaction list, the projected balance in the account list).
  - **Cards:** a card above the level shows only its title and opens with a click (the balance
    forecast in Accounts).
  - **Codes:** at Basic, the card and figure codes ("03.F", "FIG. 03.F1") and the technical lines
    at the bottom of the menu (cipher, auto-lock) step aside.
- **Wording**
  - With the language style "Very simple" (the default at Basic), labels and subtitles that
    have a plain variant use it: "Owed on cards" becomes "To pay on the cards".
  - The names of screens and tabs are the same at every level and in every style.
- **Agent**
  - **Basic:** Simple language, terms explained, encouraging tone
  - **Intermediate:** Clear, without unnecessary jargon
  - **Full:** Technical

- "See full dashboard" shows the whole dashboard at any level (remembered on the computer);
  "Back to the simple dashboard" undoes it.
- Nothing folded is out of reach: a link, the search (⌘K), a shortcut or the agent opens a tab
  under "More" as the active one.
- Choosing a level (Settings › Profile or the "Mode" selector) also moves the language style to
  the one of that level, unless the person had picked a style by hand.
- The tone (Settings › Profile › Language style) goes into the agent's instructions (`profile::prompt_line`),
  with the goal and the type of income (variable income and benefits change the tips).
- "What is this?" explanations (`content/glossary.ts`) and tips of the day (`content/tips.ts`) are
  content in a file, filtered by level, goal and income.
- **`?` icons** (`design/help.tsx`): at Basic, every label that mentions a glossary
  term (cards, measures, key/value pairs, fields and table headers) gets a `?`
  that explains the term on hover or on focus with Tab, in the profile's tone (very simple or
  balanced/technical). At Intermediate, only technical terms (CDI, XIRR, come-cotas…); at
  Full, none. Settings › Profile › "Term explanations" switches to Always or Never.
  New term: an entry in `GLOSSARY` with `simples`, `equilibrado` (optional), `upTo` and the
  label fragments that identify it (`match`).

## For whoever writes a screen

The screens declare; the shared components decide. No screen branches on the level by hand.

- **Tabs:** build the list as `LevelTab[]` and render it with `LevelTabsList`
  (`design/components/LevelTabs.tsx`). `level` is required: a new tab does not compile without
  deciding who sees it. Add the list to `TAB_LISTS` in `app/basicMode.test.tsx`, which keeps
  the Basic level at four tabs or fewer per screen.
- **Form fields, filters, actions:** wrap them in `MoreOptions`, or use `useFold` when the folded
  pieces sit in more than one place (`design/components/MoreOptions.tsx`). Pass `defaultOpen`
  when a folded field already holds a value, and `resetKey` in a dialog that stays mounted.
  `always` folds at every level: only for a long list of optional parameters that even the full
  level does not need in view (the consórcio simulator).
- **Columns:** `minLevel` on the column (`design/components/dataColumns.tsx`).
- **Cards:** `minLevel` on `InstrumentCard`.
- **Plain wording:** add a `.simples` attribute to the message in the four catalogs
  ([locales/GUIDE.md](../locales/GUIDE.md)). It must describe exactly the same value: the basic
  mode shows fewer numbers, never a different one.
- **Level in code:** `useUiLevel()` (design) or `useLevel()` (app). Outside the shell, and while
  the profile loads, the level is Full.

## Ideas not yet done

The Dashboard's "Your next step" and "Close the month" ([to-resolve.md](to-resolve.md)) already
cover the order between debts and the emergency fund and the month's report. These remain as ideas:

1. Micro-lessons of 1 to 2 minutes filtered by level, and tips driven by behavior (a category
   that grew, repeated small expenses).
2. An adapted budget (50/30/20 or 70/20/10 for lower or variable income).
3. A suggestion to move up a level after milestones (30 days of use, emergency fund created).
