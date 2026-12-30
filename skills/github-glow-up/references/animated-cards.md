# Animated project cards

Each project gets a small card with its own animation. A stranger understands what it is before reading a word.

They're SVG files kept in the profile repository. GitHub shows them as images: no server, no third-party service, no token.

## 1. Choose
Four or five main projects, best first, and up to four small ones. One idea per card, **the thing only that project does**: a language types its own code, a drawing app grows a drawing, a horror game blinks.

## 2. Use their real art
Look in the repositories for sprites, logos, palettes and screenshots. Check the license and who made each one. Don't use characters or logos that belong to a company. If there's no art, draw something simple in code and say it's new.

Any code shown on a card must really run, and print what the card says.

## 3. Build
`scripts/card.py` draws the frame, the title, the tags and the alt text, and has helpers for sprite sheets and previews. Write a small script in the profile repository that imports a copy of it, so the cards can be rebuilt.

What works inside a README image:
- CSS animations and SMIL (`<animateMotion>`), **no JavaScript, no hover, no links inside**. The whole card is the link
- Nothing from outside: pictures go in as data URIs, fonts are the reader's own
- Sprites: `steps(n)` and `image-rendering: pixelated`
- `prefers-reduced-motion`: the card must look finished when nothing moves
- No fast flashing. Loops of 6 to 12 seconds, calm most of the time
- Keep each file small, under about 100 KB

## 4. Look at it
Use `preview()` to freeze every card at several moments and take a picture. Check: does anything cover a face or a title? Does the text fit? Can it be read at half width, on a phone? Does it look good on a light page too?

## 5. The README
```html
<p align="center">
  <a href="REPO"><img src="cards/one.svg" width="100%" alt="Name: what it is"></a>
  <a href="REPO"><img src="cards/two.svg" width="49%" alt="Name: what it is"></a>
  <a href="REPO"><img src="cards/three.svg" width="49%" alt="Name: what it is"></a>
</p>
```
Two per row at most: three are too small to read. Under the cards, credit teammates and add content warnings as normal text. Keep the parts that sound like the person.

After publishing, open the profile and check that every card moves and every link works. If an old version shows, GitHub's image cache may need a few minutes.
