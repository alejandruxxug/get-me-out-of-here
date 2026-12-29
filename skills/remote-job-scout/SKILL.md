---
name: remote-job-scout
description: Find internships, student jobs and remote work open to someone's country in the Hacker News "Who is hiring?" threads and company job boards, check the real requirements, and rank them. Use this whenever the user asks for remote jobs, internships that sponsor visas, "look on Hacker News", "who is hiring", startup jobs, or needs income to pay for moving abroad.
---

# Remote Job Scout

A job that pays in a strong currency can fund the rest of the plan.

## 1. Pull the posts

```bash
python3 scripts/hn_jobs.py --months 3 --country colombia --region "latam|latin america"
```

It uses the public Hacker News search API, with no login. It prints internships and student roles first, then junior roles open worldwide or to the region. `--grep "ocaml|compiler"` adds a search of your own.

**More places to look:** GitHub repositories that track internships. Search for the year plus "internships", and prefer ones updated this week with a visa column or a downloadable file. Filter by visa, country and pay currency, and read the visa sentence itself: "we do not sponsor" also contains the word "sponsor".

## 2. Open the real posting
The thread is only a lead. On the company's page check:
- **Where:** "remote" may mean remote inside one country
- **Who:** enrolled students, graduation window, people already living there
- **Visa:** offered, refused or not mentioned
- **Contract:** employee or contractor, pay, hours
- **Is it still open?** Has the company changed its name or address?

## 3. Check that it's real
Look for a product, public code, named people and a normal application. Warn about very new companies. **Never pay to get a job,** and never send ID or bank details before a contract that has been read.

## 4. Rank

| Job | Pay | Hours | They want | I have | Problem |
|---|---|---|---|---|---|

Score each one with `worth-it`. For a 4 or 5, find the contact and draft the email in the same session.

Put one job at the top. Add up its hours with study and current work, and say so if it doesn't fit in a week.

## 5. Apply
Use `honest-resume`, then `email-wave`. Before a call, `say-it-out-loud`.

New threads appear around the first weekday of each month.
