//! VS Code's own cases for its editor, run against `TextEdit`.
//!
//! Needed as the measure of "like VS Code": each case is a text, the carets,
//! keys, and what must come out, written by the people who fixed the bug it
//! names. They are from
//! `src/vs/editor/{test/browser/controller,test/browser/commands,contrib}` of
//! <https://github.com/microsoft/vscode>, written again in Rust; `README.md`
//! in this folder lists those left out and why.
//!
//! ```text
//! Copyright (c) Microsoft Corporation. All rights reserved.
//! Licensed under the MIT License:
//!
//! Permission is hereby granted, free of charge, to any person obtaining a
//! copy of this software and associated documentation files (the "Software"),
//! to deal in the Software without restriction, including without limitation
//! the rights to use, copy, modify, merge, publish, distribute, sublicense,
//! and/or sell copies of the Software, and to permit persons to whom the
//! Software is furnished to do so, subject to the following conditions:
//!
//! The above copyright notice and this permission notice shall be included in
//! all copies or substantial portions of the Software.
//!
//! THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
//! IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
//! FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
//! AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
//! LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING
//! FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
//! DEALINGS IN THE SOFTWARE.
//! ```

mod carets;
mod comments;
mod cursor;
mod editor;
mod indent;
mod line_ends;
mod lines;
mod places;
mod typing;
mod words;
