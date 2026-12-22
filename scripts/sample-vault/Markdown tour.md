---
type: note
created: 2026-03-02
aliases:
  - Tour
tags:
  - reference/markdown
---
# Heading level 1

## Heading level 2

### Heading level 3

#### Heading level 4

##### Heading level 5

###### Heading level 6

## Text

A paragraph with **bold**, *italic*, ***both***, ~~struck through~~, ==highlighted== and `inline code`.
A comment follows %%that reading mode must not show%% on the same line.

%%
A block comment.
It spans several lines.
%%

Tags in text: #reference #learning/memory #a #a/b #ab. A tag in code does not count: `#not-a-tag`.

Raw HTML is shown or dropped, never run: <b>bold by HTML</b> <script>window.sampleScriptRan = true</script>

## Links

- By name: [[Spaced repetition]]
- With an alias: [[Spaced repetition|the spacing effect]]
- To a heading: [[Spaced repetition#Why it works]]
- To a heading below a heading: [[Spaced repetition#Why it works#Effort]]
- To a block: [[Spaced repetition#^interval-rule]]
- To a heading of this note: [[#Tables]]
- To a note that does not exist: [[Interleaving]]
- A heading that does not exist: [[Spaced repetition#No such heading]]
- A web address: [JSON Canvas](https://jsoncanvas.org/)

## Lists and tasks

- First
- Second
  - Nested
    - Nested twice
- Third

1. One
2. Two
   1. Two, part one
3. Three

- [ ] An open task
- [x] A done task
  - [ ] A nested open task

## Quotes and callouts

> A quote of one paragraph.
>
> > A quote inside it.

> [!note]
> A note callout without a title.

> [!abstract] Abstract with a title
> Body with **bold** and a [[Spaced repetition|link]].

> [!info] Info
> Body.

> [!todo] Todo
> - [ ] A task inside a callout

> [!tip]+ Tip, open and foldable
> Body.

> [!success] Success
> Body.

> [!question]- Question, folded
> Hidden until opened.

> [!warning] Warning
> Body.

> [!failure] Failure
> Body.

> [!danger] Danger
> Body.

> [!bug] Bug
> Body.

> [!example] Example
> Body.

> [!quote] Quote
> Body.

Aliases of the types:

> [!summary] summary
> Body.

> [!tldr] tldr
> Body.

> [!hint] hint
> Body.

> [!important] important
> Body.

> [!check] check
> Body.

> [!done] done
> Body.

> [!help] help
> Body.

> [!faq] faq
> Body.

> [!caution] caution
> Body.

> [!attention] attention
> Body.

> [!fail] fail
> Body.

> [!missing] missing
> Body.

> [!error] error
> Body.

> [!cite] cite
> Body.

> [!unheard-of] An unknown type is drawn as a note
> Body.

## Tables

| Method   | Days | Result |
|:---------|:----:|-------:|
| Massed   |  1   |     41 |
| Spaced   |  7   |     68 |
| With [[Spaced repetition\|a link]] | 30 | `74` |

## Code

```ts
export function nextInterval(days: number, recalled: boolean): number {
  return recalled ? days * 2 : 1; // start again after a miss
}
```

```rust
fn main() {
    println!("{}", 2 + 2);
}
```

```python
def halve(x: float) -> float:
    return x / 2
```

```
No language: #not-a-tag and [[not a link]].
```

---

## Footnotes

A claim with a footnote.[^1] Another with a named one.[^ebbinghaus] One written inline.^[The text of an inline footnote.]

[^1]: The first footnote.
[^ebbinghaus]: A footnote with two lines,
    the second indented.

## Math

Inline: $R = e^{-t/S}$ in a sentence. A price such as $5 is not math.

$$
S_{n+1} = S_n \cdot \left(1 + \frac{a}{S_n}\right)
$$

## Images

From the vault:

![[landscape.png]]

With a width: ![[landscape.png|160]]

With a width and a height: ![[landscape.png|160x80]]

As Markdown: ![A small landscape](Attachments/landscape.png)

From the web, loaded only when asked for: ![A remote picture|200](https://example.org/picture.png)

## Embeds

The whole note:

![[Effort]]

A heading's section:

![[Spaced repetition#Why it works]]

A block:

![[Spaced repetition#^interval-rule]]

A target that does not exist:

![[Interleaving]]

A cycle:

![[Loop one]]
