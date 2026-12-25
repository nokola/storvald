---
date: 2026-12-25
---
# Source Code Editors are Dead

In the age of AI, source code is no longer your human output. It is similar to assembly or machine code. 

You still have value; it's somewhere else.

**TL;DR;** If you'd like to see AI-built app with the below concepts, try [Fantasia Painter - Apps on Google Play](https://play.google.com/store/apps/details?id=com.datcompany.fantasiapainter) (Android only, for now.)

## If not code, then what is your creative output?

Three things: **Intent**, **Decisions**, **Context** aka **IDC**.

Plainly: Your prompts; the goals within them; decisions you make; AI context like skills, rules, and memory.

Today we focus on source code in reviews. Let's start focusing on IDC (or how some may call it, the DIC, dirty mind and all)

Each "code" review ideally will have IDC visible.

Are we obsolete? It depends on how clear you can express what you want without code? Soft skills go brrrrr.

### Intent - "what do I mean this software to do?"

Intent is something a human has. The clearer you can express it for AI, the better.

Examples of initial intent sent to AI:

> "I would like to enable sending email to the developers in unobtrusive way. Maybe a Send Feedback button? I'm thinking something right under the main menu, but de-emphasized e.g. a button with outline only, unfilled or an underlined hyperlink. I'd also like to make it easy to send the feedback when the user finds something unexpected. Some options - keep one button in main menu, have button for feedback in each UI, detect when user types a shortcut that is no-op and ask them what they meant, then send this. What are some ways to approach sending feedback with pros/cons for each? Goal is easy to use, and capture the important classes of issues early."

This is a good starting intent that can benefit of some back-and-forth human AI discussion.

> "Make no mistakes" 

This is almost the least clear intent. It tells the AI *I have something in mind* but it does not tell what.

> I like to append for new features: "reminder code goals: make it easy to read/write/maintain and perfomant, with rust-y ergonomics: no hidden action at a distance, one thing per action, pragmatic."

This is partial intent - useful as reminder for AI what matters. Especially in longer contexts.

Iterate on your intent with AI. 

In Example 1, I would have a back-and-forth conversation with the AI, sometimes for hours to clarify details before a single code line is written.

Here's a screenshot at the "end intent" of one such hour-long conversation about adding turnstile animations in [Gogo UI](https://github.com/nokola/storvald#gogo):

![image.png](image.png)

The initial intent is now expanded into very specific details. It's more clear, more actionable. When combined with the rest oc IDC will **result in higher quality output and less or no slop.**

### Decisions

Decisions are two things:

1. **How to do something** - "put this button in top left vs center of screen"
2. **Tradeoffs** - "it's OK to use 100MB more RAM to keep load under 50ms"

They come directly from the intent conversation and as the AI writes code and finds undiscussed issues in your app. 

Document these.

Below: example decisions presented by AI in the course of developing Rinko - a Rust language interpreter:

![image.png](image-2.png)

Excerpt from above screenshot:

> **Look at these three first: they're the closest calls**

| **#** | **What happens now** | **The other choice** |
| --- | --- | --- |
| 1 | You change the starting value of a `static` while the app runs: the new value replaces the current one at once, so a counter in it jumps back | Keep the current value until the next start |
| 2 | You edit `main` while an app with a window runs: it goes on, and a button offers **Run again to see your changes**. A program without a window restarts by itself | Restart both |
| 3 | A test that runs longer than a minute counts as failed (3 minutes the first time, more for tests known to be slow) | A longer limit |

Each of these decisions is kept in a todo tracker, that the AI can expand and explain for me, see end of this blog post.

### Context - Skills and Rules

Context is the skills, memories, and rules. But, DRY. Don't repeat yourself.

Context is structured:

1. **System context** - shared accross all your projects. So you don't have to repeat for every project that "performance matters" or "use XYZ design choices"
   1. **Rules** - your rules (the human) and AI's rules. Good to have the distinction so **AI does not override and forget what's important**
   2. **Memory.** Two types: **Public** - what can go in source control. **Private** - details about your system, for example you may have mentioned to only use drive D: or specific folder. Does not go in source control
   3. **Skills** - Skills from you or from the IDE
2. **Project context** - same as system with Rules, Memory, Skills and Public/Private, except per project since it doesn't apply cross project.

Here's an example of Storvald's IDE Context:

![image.png](image-3.png)

Notive that I have quite a bit System public memory (44) and just a few private (3) - lots of reuse. 

And I have 7 skills that come from my IDE (Storvald), 18 that I contributed. It helps keep my stuff organized.

## What about "code" reviews?

You're not writing code anymore. You're not reviewing code.

You're creating and reviewing Intent, Decisions, Context - the IDC review.

Code is still there if you need it, and it some cases you might. The same way that sometimes you need assembly. 

## What about the new editors (IDEs?)

If you want an editor that makes it easier to keep track of the above concepts, I'm building one: [Storvald](https://storvald.dev). More so, Storvald is built with Storvald, so if it's good we know that the concepts work. 

Disclaimer: Storvald is built for fast iteration with AI while improving code output quality and preserving intent. Code editing is a secondary goal. It works, but if you expect all the bells and whistles of a legacy code editor, this isn't it.

It does have some cool tech like hot reload for Rust code, delightfully simple UI language (gogo) that AIs thrive with, and it starts fairly fast so you can focus on the things we discussed.

Here's what a project looks like in Storvald:

![storvald1_annotated.png](storvald1_annotated.png)

At a glance, it has your AI chats, TODO-s taht track IDC - Intent, Decisions. Context is below, not on screen. And Files is also further down.

Here's a video showing a few functions: [https://youtu.be/r6JfbRNee8k](https://youtu.be/r6JfbRNee8k)

<iframe width="560" height="315" src="https://www.youtube.com/embed/r6JfbRNee8k?si=gLUehITvqINwG06q" title="YouTube video player" frameborder="0" allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture; web-share" referrerpolicy="strict-origin-when-cross-origin" allowfullscreen></iframe>

Storvald will track TODOs, Decisions, Intent, and Context for you, so you **don't miss crucial stuff while developing**. 

Bye bye compaction fears (sort of 😁, mostly):

![image.png](image-4.png)

## But wait, is it good?

Try [Fantasia Painter - Apps on Google Play](https://play.google.com/store/apps/details?id=com.datcompany.fantasiapainter) Android only, for now. It's rebuilt from scratch in Rust from Unity code.

![image.png](image-5.png)

Fantasia Painter screens above.

With this new method:

1. Ported the app from Unity to Rust in \~4 weeks
2. Reduced startup time by \~15x
3. Reduced crash rate to it's lowest ever
4. Added 20-ish new features
5. Fixed 5 or 6 bugs that were bugging me for years.

## Conclusion

Storvald is in heavy development, so is life. Get it on [https://storvald.dev](https://storvald.dev) if you so desire.

⚠️This is not a vibe coding tool. You need to be present, babysit, discuss, and ponder with the AI. Pride of craftsmanship and all. FFS don't slop it, let's build software that elevates life.

## Feedback welcome. Please open issues or discussion on Github: [nokola/storvald](https://github.com/nokola/storvald). I don't have time to support multiple communities yet, since I'm excited to keep building my apps.
