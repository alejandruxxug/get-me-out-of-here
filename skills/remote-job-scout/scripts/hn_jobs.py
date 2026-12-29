#!/usr/bin/env python3
"""List internships and junior remote jobs from Hacker News "Who is hiring?" threads."""
import argparse
import html
import json
import re
import urllib.request

API = "https://hn.algolia.com/api/v1"


def get(path):
    req = urllib.request.Request(API + path, headers={"User-Agent": "remote-job-scout"})
    with urllib.request.urlopen(req, timeout=60) as r:
        return json.load(r)


def clean(text):
    return re.sub(r"\s+", " ", html.unescape(re.sub(r"<[^>]+>", " ", text or ""))).strip()


def posts(months):
    hits = get("/search_by_date?tags=story,author_whoishiring&hitsPerPage=50")["hits"]
    threads = [h for h in hits if "who is hiring" in h["title"].lower()][:months]
    for t in threads:
        for c in get("/items/" + t["objectID"])["children"]:
            text = clean(c.get("text"))
            if len(text) > 60:
                yield t["created_at"][:7], c["id"], text


def show(title, rows, limit):
    print(f"\n## {title}: {len(rows)}")
    for month, pid, text in rows[:limit]:
        print(f"\n[{month}] https://news.ycombinator.com/item?id={pid}\n{text[:400]}")


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--months", type=int, default=2, help="how many monthly threads to read")
    p.add_argument("--country", default="", help="your country, for example colombia")
    p.add_argument("--region", default="", help="regex for your region, for example 'latam|latin america'")
    p.add_argument("--grep", default="", help="extra regex to search for")
    p.add_argument("--limit", type=int, default=30, help="maximum posts per section")
    a = p.parse_args()

    student = re.compile(r"\b(interns?|internships?|working student|student (software )?(engineer|developer))\b", re.I)
    junior = re.compile(r"\b(junior|new grads?|entry.level|early.career)\b", re.I)
    places = [r"worldwide", r"anywhere", r"remote \(global", r"global remote", r"remote global"]
    places += [x for x in (re.escape(a.country), a.region) if x]
    place = re.compile("|".join(places), re.I)

    rows = list(posts(a.months))
    print(f"{len(rows)} posts read")
    show("Internships and student roles", [r for r in rows if student.search(r[2])], a.limit)
    show("Junior roles open worldwide or to your region",
         [r for r in rows if junior.search(r[2]) and place.search(r[2]) and not student.search(r[2])], a.limit)
    if a.grep:
        extra = re.compile(a.grep, re.I)
        show(f"Matches for {a.grep}", [r for r in rows if extra.search(r[2])], a.limit)


if __name__ == "__main__":
    main()
