"""Makes the blog's pages, and `website/blog/index.html`, which lists them, newest
first. `.github/workflows/website.yml` runs it and uploads the website at each
push. To look at the pages first:

    python3 scripts/build-blog.py

On Windows Python is `python`. It needs one package, installed once:

    python3 -m pip install markdown-it-py==4.4.0

A post is one of these. Its page is made beside its `.md`:

- a file, `website/blog/<name>.md`, for the page `blog/<name>.html`
- a folder with one `.md` of any name and its pictures, `website/blog/<name>/`,
  for the page `blog/<name>/`

A post starts with its date, then its title:

    ---
    date: 2026-12-25
    description: One line for search results and link previews.
    ---
    # Intro notes

`description` may be left out: the post's first paragraph is used. The rest is
Markdown as GitHub reads it, with tables and ~~struck~~ text. HTML in a post is
kept as written, so a video's `<iframe>` works.

Every page is `website/blog/_template.html` with `{{title}}`, `{{description}}`,
`{{address}}`, `{{content}}` and `{{site}}` filled in. `{{site}}` is the way from
the page up to the website's folder: `../` or `../../`. The page of a `.md` that is gone is
deleted. Git ignores the pages: the `.md` files are the source.
"""

import dataclasses
import datetime
import html
import pathlib
import re
import sys

MARKDOWN_IT_VERSION = "4.4.0"
INSTALL_LINE = f"    python -m pip install markdown-it-py=={MARKDOWN_IT_VERSION}"
try:
    import markdown_it
except ImportError:
    sys.exit(f"build-blog: the package `markdown-it-py` is not installed. Install it:\n{INSTALL_LINE}")
if markdown_it.__version__ != MARKDOWN_IT_VERSION:
    sys.exit(
        f"build-blog: `markdown-it-py` is {markdown_it.__version__}, and this script is checked "
        f"with {MARKDOWN_IT_VERSION}. Install that one:\n{INSTALL_LINE}"
    )

SITE_ADDRESS = "https://storvald.dev"
BLOG_FOLDER = pathlib.Path(__file__).resolve().parent.parent / "website" / "blog"
TEMPLATE_FILE = BLOG_FOLDER / "_template.html"
FIRST_LINE_OF_A_PAGE = "<!doctype html>\n"
# Start of the line this script writes into each page it makes.
#
# Needed so it deletes only its own pages, never a page written by hand.
MADE_BY_MARK = "<!-- Made by scripts/build-blog.py"
DESCRIPTION_MAX_CHARS = 160
START_OF_A_POST = "    ---\n    date: 2026-12-25\n    ---\n    # Title"

MARKDOWN = markdown_it.MarkdownIt("commonmark").enable(["table", "strikethrough"])


@dataclasses.dataclass
class Post:
    """One `.md` file of the blog, read and converted."""

    source: pathlib.Path
    page: pathlib.Path
    date: datetime.date
    title: str
    description: str
    content: str


def path_in_blog(file: pathlib.Path) -> str:
    return file.relative_to(BLOG_FOLDER).as_posix()


def link_to(page: pathlib.Path) -> str:
    """Returns the link to a page from the list of posts: `intro.html`, or
    `intro/` for the page of a folder.
    """
    return path_in_blog(page).removesuffix("index.html")


def stop(file: pathlib.Path, why: str) -> None:
    """Ends the script with what is wrong in `file` and how to fix it."""
    sys.exit(f"build-blog: website/blog/{path_in_blog(file)}: {why}")


def find_posts() -> list[tuple[pathlib.Path, pathlib.Path]]:
    """Returns the `.md` of each post and the page it becomes.

    Stops the script when a folder has more than one: there is one page for each
    folder.
    """
    found = [(file, file.with_suffix(".html")) for file in sorted(BLOG_FOLDER.glob("*.md"))]
    pages_of_folders: dict[pathlib.Path, pathlib.Path] = {}
    for file in sorted(BLOG_FOLDER.glob("*/*.md")):
        page = file.with_name("index.html")
        if page in pages_of_folders:
            stop(file, f"`{pages_of_folders[page].name}` is in this folder too. Keep one `.md` in a post's folder.")
        pages_of_folders[page] = file
        found.append((file, page))
    return found


def plain_text(inline) -> str:
    """Returns the text of one line of Markdown with its marks left out:
    `**Intro** notes` gives `Intro notes`.

    Needed for a page's `<title>` and description, which show HTML tags as
    typed.
    """
    parts: list[str] = []
    for child in inline.children:
        if child.type in ("softbreak", "hardbreak"):
            parts.append(" ")
        elif child.type != "html_inline":
            parts.append(child.content)
    return "".join(parts).strip()


def shorten(text: str) -> str:
    """Returns `text`, cut at a word's end with `…` when it is longer than a
    search result shows.
    """
    if len(text) <= DESCRIPTION_MAX_CHARS:
        return text
    return text[:DESCRIPTION_MAX_CHARS].rsplit(" ", 1)[0].rstrip(".,;:") + "…"


def date_in_words(date: datetime.date) -> str:
    return f"{date.day} {date:%B} {date.year}"


def read_post(file: pathlib.Path, page: pathlib.Path) -> Post:
    """Reads one post: its date and description between the `---` lines, its
    title from the `# ` line under them, and the rest as HTML.

    Stops the script, with the fix, when the date or the title is missing.
    """
    if page == BLOG_FOLDER / "index.html":
        stop(file, "`index.html` is the list of posts. Give this post another name.")
    text: str = file.read_text(encoding="utf-8").replace("\r\n", "\n")
    head = re.match(r"---\n(.*?)\n---\n", text, re.DOTALL)
    if head is None:
        stop(file, f"does not start with its date. Start the file with:\n{START_OF_A_POST}")

    fields: dict[str, str] = {}
    for line_number, line in enumerate(head.group(1).splitlines(), start=2):
        key, colon, value = line.partition(":")
        if not colon or key.strip() not in ("date", "description"):
            stop(
                file,
                f"line {line_number}, `{line}`, is neither `date: 2026-12-25` nor "
                "`description: one line`. Only those two go between the `---` lines.",
            )
        fields[key.strip()] = value.strip()
    try:
        date = datetime.date.fromisoformat(fields.get("date", ""))
    except ValueError:
        stop(file, "needs `date: 2026-12-25` (year-month-day) between its `---` lines.")

    tokens = MARKDOWN.parse(text[head.end():])
    if len(tokens) < 3 or tokens[0].type != "heading_open" or tokens[0].tag != "h1":
        stop(file, "has no title. Write `# Title` on the line under the second `---`.")
    # A heading is three tokens: its opening tag, its text, its closing tag.
    title: str = plain_text(tokens[1])
    body = tokens[3:]

    description: str = fields.get("description", "")
    if not description:
        for index, token in enumerate(body):
            if token.type == "paragraph_open" and token.level == 0:
                description = shorten(plain_text(body[index + 1]))
                break
    if not description:
        stop(file, "has no paragraph to describe it. Add `description: one line` under its date.")

    heading: str = MARKDOWN.renderer.render(tokens[:3], MARKDOWN.options, {})
    content: str = (
        heading
        + f'<p class="date"><time datetime="{date.isoformat()}">{date_in_words(date)}</time></p>\n'
        + MARKDOWN.renderer.render(body, MARKDOWN.options, {})
    )
    return Post(file, page, date, title, description, content)


def list_of_posts(posts: list[Post]) -> str:
    """Returns the content of `index.html`: every post's title, date and
    description, in the order given.
    """
    if not posts:
        return "<h1>Blog</h1>\n<p>No posts yet.</p>"
    rows: list[str] = []
    for post in posts:
        rows.append(
            f'<li><a href="{link_to(post.page)}">{html.escape(post.title)}</a>\n'
            f'<p class="date"><time datetime="{post.date.isoformat()}">{date_in_words(post.date)}</time></p>\n'
            f"<p>{html.escape(post.description)}</p></li>"
        )
    return '<h1>Blog</h1>\n<ul class="posts">\n' + "\n".join(rows) + "\n</ul>"


def write_page(template: str, file: pathlib.Path, source: str, title: str, description: str, content: str) -> None:
    """Writes `file`: the template with its `{{names}}` filled in, and a
    second line that says which file the page was made from.

    Stops the script when the template has a `{{name}}` this script does not
    fill: the page would show it as typed.
    """
    values: dict[str, str] = {
        "title": html.escape(title),
        "description": html.escape(description),
        "address": f"{SITE_ADDRESS}/blog/{link_to(file)}",
        "content": content.rstrip("\n"),
        "site": "../" * len(file.relative_to(BLOG_FOLDER).parts),
    }

    def fill(name: re.Match) -> str:
        if name.group(1) not in values:
            stop(TEMPLATE_FILE, f"`{name.group(0)}` is not filled. The names are {', '.join(values)}.")
        return values[name.group(1)]

    page: str = re.sub(r"\{\{(\w+)\}\}", fill, template)
    made_by: str = f"{MADE_BY_MARK} from {source}: change that, then run the script again. -->\n"
    page = FIRST_LINE_OF_A_PAGE + made_by + page[len(FIRST_LINE_OF_A_PAGE):]
    file.write_text(page, encoding="utf-8", newline="\n")


def main() -> None:
    template: str = TEMPLATE_FILE.read_text(encoding="utf-8").replace("\r\n", "\n")
    if not template.startswith(FIRST_LINE_OF_A_PAGE):
        stop(TEMPLATE_FILE, "must start with the line `<!doctype html>`.")

    posts: list[Post] = [read_post(file, page) for file, page in find_posts()]
    posts.sort(key=lambda post: (post.date, post.page), reverse=True)

    written: set[pathlib.Path] = set()
    for post in posts:
        write_page(template, post.page, post.source.name, post.title, post.description, post.content)
        written.add(post.page)
    index = BLOG_FOLDER / "index.html"
    write_page(template, index, "the `.md` files beside it", "Blog", "Storvald's blog.", list_of_posts(posts))
    written.add(index)

    for file in sorted(BLOG_FOLDER.glob("**/*.html")):
        if file in written or file == TEMPLATE_FILE:
            continue
        with file.open(encoding="utf-8") as page:
            first_lines: str = page.read(400)
        if MADE_BY_MARK in first_lines:
            file.unlink()
            print(f"deleted website/blog/{path_in_blog(file)}: its .md is gone")

    for post in posts:
        print(f"website/blog/{path_in_blog(post.page)}  {post.date.isoformat()}  {post.title}")
    print(f"website/blog/index.html  {len(posts)} post{'' if len(posts) == 1 else 's'}")


if __name__ == "__main__":
    main()
