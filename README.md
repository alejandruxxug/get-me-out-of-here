<p align="center">
  <img src="docs/art/icon.png" width="128" alt="Icon: an open door with light coming out, and a shovel next to it">
</p>

<h1 align="center">get me out of here</h1>

<p align="center"><i>Feeling stuck? Pick up the job shovel.</i> ⛏️</p>

<p align="center">
  <a href="https://github.com/alejandruxxug/get-me-out-of-here/actions/workflows/ci.yml"><img src="https://github.com/alejandruxxug/get-me-out-of-here/actions/workflows/ci.yml/badge.svg" alt="Tests"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-ffa866" alt="MIT license"></a>
  <a href="#skills"><img src="https://img.shields.io/badge/Claude%20Code-16%20skills-4a3a8c" alt="16 Claude Code skills"></a>
  <a href="#the-app"><img src="https://img.shields.io/badge/app-written%20in%20Rust-1a1238" alt="App written in Rust"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#the-app">The app</a> ·
  <a href="#skills">Skills</a> ·
  <a href="#degrees-already-inside">Degrees</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

![A pixel night: a paper plane flies from an open door to a city far away](docs/art/banner.gif)

Open-source [Claude Code](https://claude.com/claude-code) skills and a small desktop app for **students and juniors who want to move abroad and don't have much money**.

Moving abroad is a hundred small questions: can I even apply, what does it really cost, who do I email, what do I say. This takes them one at a time, and doesn't stop at a list of links.

<table>
  <tr>
    <td colspan="2"><img src="app/assets/screenshot-scout.png" alt="The Scout tab: a box to say what you want, a DIG button, and a find with its email written"><br><sub><b>Dig</b>: say what you want, and the finds come back with the email already written</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="app/assets/screenshot.png" alt="A world map with arcs from home to each place contacted"><br><sub><b>Map</b>: every email you sent, who answered, who to write to next</sub></td>
    <td width="50%"><img src="app/assets/screenshot-degrees.png" alt="A list of degrees with money, dates and the catch"><br><sub><b>Degrees</b>: read on their official pages, with the catch on every card</sub></td>
  </tr>
</table>

<sub>Everything in these pictures except the degrees is made-up sample data.</sub>

## Install

You need [Claude Code](https://claude.com/claude-code). The app also needs [Rust](https://rustup.rs).

```bash
git clone https://github.com/alejandruxxug/get-me-out-of-here.git
cd get-me-out-of-here
scripts/install.sh          # the skills
scripts/install.sh --app    # the skills and the app
```

It links the skills into `~/.claude/skills` and never replaces one you already have. Then tell Claude: *"get me out of here"*.

**On Windows,** copy the folders inside `skills` into `.claude\skills` in your user folder.

## How it works

1. **Say what you want.** "A paid robotics internship." "A master's I can afford."
2. **Claude digs,** round after round, each one from a new angle. Every find gets checked on its official page: can *you* apply, what's left to pay, when it closes.
3. **You get something to send:** an email already written, or the application page.
4. **You read it, change it and send it.** Claude never presses send.
5. **It goes on your map,** with a day to follow up. Then the next one.

## The app

```bash
cd app
cargo run --release                 # your map
cargo run --release -- --sample     # just looking, with made-up data
```

- **Map:** an arc from home to every place you wrote to, with its status and next follow-up.
- **Scout:** type a wish and press **DIG**. Finds arrive with **Read the email** or **Apply**, and **I sent it** puts them on the map.
- **Degrees:** bachelor's, transfers, master's and PhDs that students from abroad can really get.
- **To do:** small steps with dates.
- **Pathway:** the visa steps to your goal country, each with its official source.

Your file lives at `~/.get-me-out-of-here/shots.json`, on your computer. It's personal, so keep it out of public repos. The app also comes with an MCP server, so Claude can add finds and drafts without touching the file by hand. `install.sh --app` prints the command to connect it.

## Skills

### Plan

| Skill | What it does |
|---|---|
| [`get-me-out-of-here`](skills/get-me-out-of-here/SKILL.md) | The main one. Asks about your situation and your money, separates the base plan from the lottery tickets, and keeps one plan file with dates. |
| [`real-cost`](skills/real-cost/SKILL.md) | The whole bill, per year and in your currency, after the scholarship. |
| [`ways-to-stay`](skills/ways-to-stay/SKILL.md) | Visas in plain language: what each one lets you do, and what happens when it ends. |

### Find

| Skill | What it does |
|---|---|
| [`dig`](skills/dig/SKILL.md) | You say what you want. It searches round after round, each time from a new angle, until there's an email or an application you can really send. |
| [`window-finder`](skills/window-finder/SKILL.md) | Finds programs, scholarships and funded degrees. Checks if **you** can apply before getting excited. |
| [`transfer-and-aid`](skills/transfer-and-aid/SKILL.md) | Changing university: who gives aid to international transfers, who doesn't, and what it really costs. |
| [`remote-job-scout`](skills/remote-job-scout/SKILL.md) | Searches Hacker News "Who is hiring?" for internships and remote jobs open to your country. Includes a small script. |
| [`worth-it`](skills/worth-it/SKILL.md) | A quick gate and a score from 1 to 5, so you apply to the best shots. |

### Send

| Skill | What it does |
|---|---|
| [`email-wave`](skills/email-wave/SKILL.md) | Short, honest emails to offices, professors and startups. You approve each one. It tracks replies and follow-ups. |
| [`email-iterator`](skills/email-iterator/SKILL.md) | Compares which email styles get real answers from each kind of reader, and picks one thing to change next. |
| [`shot-map`](skills/shot-map/SKILL.md) | Keeps every email and application you sent on a map, with its status and next follow-up. Comes with a small desktop app. |

### Show who you are

| Skill | What it does |
|---|---|
| [`honest-resume`](skills/honest-resume/SKILL.md) | One page where you can defend every line, including the work you did with AI. |
| [`hiring-panel`](skills/hiring-panel/SKILL.md) | Seven Claudes try to reject your resume, then rebuild it. By [Alex Chen](https://github.com/alexyc9381/hiring-panel-skill), included unmodified. |
| [`essay-panel`](skills/essay-panel/SKILL.md) | Helps you find the story for your personal essay, in your own words, then seven readers judge it like admissions people. It never writes it for you. |
| [`github-glow-up`](skills/github-glow-up/SKILL.md) | A GitHub profile a stranger understands in ten seconds. |
| [`say-it-out-loud`](skills/say-it-out-loud/SKILL.md) | Mock interviews for people who freeze or think they're cooked. |

## Degrees already inside

**72 doors in 33 states,** read on their official pages on December 30, 2026: 19 for transfers, 22 for bachelor's, 13 for computer science master's and 18 for computer science PhDs. Each card has the money, the dates, the office to write to and the catch. A few examples:

| | Where | The money | The catch |
|---|---|---|---|
| Transfer | [University of Wisconsin-Superior](https://uwsuper.edu/paying-for-college/international-students/) | $20,510 a year with housing, meals and insurance, 2026-27. Books are extra. | Small and very cold. |
| Transfer | [University of Central Arkansas](https://uca.edu/internationaladmissions/cost-of-attendance/) | $25,000 a year with housing, meals, insurance and books. | You have to live in university housing. |
| Transfer | [University of North Carolina at Pembroke](https://uncp.edu/admissions/nc-promise.html) | $27,803 a year, 2026-27, before insurance. | Tuition goes up about $1,000 a year from fall 2027. Transcripts need an outside evaluation. |
| Bachelor's | [Berea College](https://www.berea.edu/admissions/admission-information/apply/checklist-items/international-faqs) | Tuition, housing, food and fees at $0. You work on campus 10 hours a week. | Fewer than 40 people a year, and rarely two from one country. |
| Bachelor's | [University of Alaska Fairbanks](https://www.uaf.edu/alaska-unlocked/) | Resident price: about $22,900 a year with housing and food, before insurance and books. | Brand new, so check it again before you plan on it. |
| Bachelor's | [Bowdoin College](https://www.bowdoin.edu/admissions/apply/international-students/index.html) | All the need they calculate, without loans. | Very few get in. The CSS Profile form is needed. |
| Master's | [Washington State University](https://gradschool.wsu.edu/finance/tuition-waivers-and-allowable-fund-types/) | Assistantship: tuition waiver and a stipend for 20 hours a week. You pay about $1,000 a semester in fees. | Competitive, and decided every semester. Usually asks for four years of study after school. |
| Master's | [University of Nevada, Reno](https://www.unr.edu/degrees/computer-science-and-engineering/ms) | A 20-hour assistantship brings tuition and insurance to $0. About $730 a semester left in fees. | PhD students usually go first, and it has to be the thesis path. |
| PhD | [University of Rochester](https://cs.rochester.edu/graduate/how-to-apply.html) | Tuition, stipend and health insurance for PhD students in good standing. | The stipend amount and the number of funded years aren't on the page. |
| PhD | [Drexel University](https://drexel.edu/cci/admissions/graduate-professional-development/computer-science-admissions-information-and-requirements/) | All PhD students are fully supported: assistantship, stipend and tuition. | December 15 was the priority date. They keep reading until February 15. |

They live in [`app/assets/degrees.json`](app/assets/degrees.json). Prices and rules change, so open the official page before you count on one. Know another door that's open? [Add it](CONTRIBUTING.md).

## Rules built in

- Nothing is sent, submitted or paid without your yes, one action at a time.
- Nothing invented on a resume or in an email.
- Official pages first. Unconfirmed things are marked ⚠️.
- Your private life stays out of the files unless you ask.
- No promises about visas or admissions. This isn't legal advice, so check the official source.

## If today is a bad day

Wanting to leave can come from a heavy place. If you're not safe, or you're thinking about hurting yourself, talk to someone now: [findahelpline.com](https://findahelpline.com) lists free helplines by country. The plan can wait until tomorrow. You matter more than the plan.

## Contributing

You don't need to code to help. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

[MIT](LICENSE). `hiring-panel` keeps its own MIT license and copyright, and the app's fonts and map data keep theirs. See [CREDITS.md](CREDITS.md).
