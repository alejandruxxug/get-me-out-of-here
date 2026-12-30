# Contributing

You don't need to code to help. If you found a door that's really open, someone in another country is looking for it.

## The idea to keep

**It has to be true for the person reading it.** A famous scholarship that's closed to them is noise. An unknown school that says "international students qualify" on its own page is gold.

## Kinds of changes

| You want to… | Do this |
|---|---|
| Add a degree or scholarship | Open an issue with the **A door that's open** template, or add it to `app/assets/degrees.json` |
| Fix something out of date | A pull request with the new facts, the official page and today's date in `checked` |
| Improve a skill | Edit its `SKILL.md`. Keep it short, in plain words, and say what it should **not** do |
| Fix the app | An issue with the **Bug** template, or a pull request with a test |

## Rules for facts

- Open the official page yourself. Blogs, videos and search summaries are only clues.
- Copy "may", "limited" and "up to" as they are. They aren't promises.
- Office addresses only, never one person's.
- Don't know? Leave it empty. An empty field is better than a guess.
- Nothing private: no names, grades, visa numbers or real emails, yours included.

## Testing

```bash
python3 scripts/check.py        # skills and links

cd app
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo run -- --sample           # the app with made-up data
```

The icon and the banner are drawn by `docs/art/make_art.py`.

## Pull requests

One topic each, with the checks green. If it changes what people see, add a screenshot made with `--sample`.
