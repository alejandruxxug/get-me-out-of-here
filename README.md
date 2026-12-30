# get-me-out-of-here

*Feeling stuck? Pick up the job shovel.* ⛏️

Open-source [Claude Code](https://claude.com/claude-code) skills for **students and juniors who want to move abroad and don't have much money**.

Moving abroad is a hundred small questions: can I even apply, what does it really cost, who do I email, what do I say. Each skill takes one of them.

**The loop:** plan → find windows → check cost and visa → score → email → apply → practice → repeat.

## Skills

| Skill | What it does |
|---|---|
| [`get-me-out-of-here`](skills/get-me-out-of-here/SKILL.md) | The main one. Asks about your situation and your money, separates the base plan from the lottery tickets, and keeps one plan file with dates. |
| [`window-finder`](skills/window-finder/SKILL.md) | Finds programs, scholarships and funded degrees. Checks if **you** can apply before getting excited. |
| [`transfer-and-aid`](skills/transfer-and-aid/SKILL.md) | Changing university: who gives aid to international transfers, who doesn't, and what it really costs. |
| [`ways-to-stay`](skills/ways-to-stay/SKILL.md) | Visas in plain language: what each one lets you do, and what happens when it ends. |
| [`real-cost`](skills/real-cost/SKILL.md) | The whole bill, per year and in your currency, after the scholarship. |
| [`worth-it`](skills/worth-it/SKILL.md) | A quick gate and a score from 1 to 5, so you apply to the best shots. |
| [`email-wave`](skills/email-wave/SKILL.md) | Short, honest emails to offices, professors and startups. You approve each one. It tracks replies and follow-ups. |
| [`email-iterator`](skills/email-iterator/SKILL.md) | Compares which email styles get real answers from each kind of reader, and picks one thing to change next. |
| [`shot-map`](skills/shot-map/SKILL.md) | Keeps every email and application you sent on a map, with its status and next follow-up. Comes with a small desktop app. |
| [`remote-job-scout`](skills/remote-job-scout/SKILL.md) | Searches Hacker News "Who is hiring?" for internships and remote jobs open to your country. Includes a small script. |
| [`honest-resume`](skills/honest-resume/SKILL.md) | One page where you can defend every line, including the work you did with AI. |
| [`hiring-panel`](skills/hiring-panel/SKILL.md) | Seven Claudes try to reject your resume, then rebuild it. By [Alex Chen](https://github.com/alexyc9381/hiring-panel-skill), included unmodified. |
| [`essay-panel`](skills/essay-panel/SKILL.md) | Helps you find the story for your personal essay, in your own words, then seven readers judge it like admissions people. It never writes it for you. |
| [`github-glow-up`](skills/github-glow-up/SKILL.md) | A GitHub profile a stranger understands in ten seconds. |
| [`say-it-out-loud`](skills/say-it-out-loud/SKILL.md) | Mock interviews for people who freeze or think they're cooked. |

## Install

```bash
git clone https://github.com/alejandruxxug/get-me-out-of-here.git
mkdir -p ~/.claude/skills
for s in get-me-out-of-here/skills/*/; do ln -s "$PWD/${s%/}" ~/.claude/skills/"$(basename "$s")"; done
```

Then tell Claude: *"get me out of here"*.

The job script needs Python 3 and nothing else. The map app needs Rust.

## The map

![The shot-map app with sample data: a world map with arcs from the home city to each place contacted, plus each one's status and follow-up date](app/assets/screenshot.png)

Every email you send is a shot. The app draws an arc from home to each city and shows who answered, who didn't, and who to write to next.

You need [Rust](https://rustup.rs). From this repo:

```bash
cd app
cargo run --release
```

It opens with sample data. Tell Claude *"add this to the map"* and it starts your own file at `~/.get-me-out-of-here/shots.json`. The app reloads when the file changes, and clicking a status saves it. To use another file, add `-- --data <path>`.

That file is personal, so keep it out of public repos.

## Rules built in

- Nothing is sent, submitted or paid without your yes, one action at a time.
- Nothing invented on a resume or in an email.
- Official pages first. Unconfirmed things are marked ⚠️.
- Your private life stays out of the files unless you ask.
- No promises about visas or admissions. This isn't legal advice, so check the official source.

## If today is a bad day

Wanting to leave can come from a heavy place. If you're not safe, or you're thinking about hurting yourself, talk to someone now: [findahelpline.com](https://findahelpline.com) lists free helplines by country. The plan can wait until tomorrow. You matter more than the plan.

## Credits

See [CREDITS.md](CREDITS.md). MIT licensed. `hiring-panel` keeps its own MIT license and copyright.
