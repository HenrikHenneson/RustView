//! Werkbank — the frame of an engineering application in egui: a ribbon, a
//! model tree and one list of commands that both of them, the menus, the
//! keyboard and the command search read from.
//!
//! # The one idea
//!
//! **A command is described once.** Its id, label, icon, description and
//! shortcut live in a [`Command`]; whether it can run right now, and why not,
//! is asked of the application through [`Host`]. The ribbon, a context menu,
//! the shortcut handler and the search field are then only different ways of
//! *showing* the same list, and none of them can drift from the others — a
//! command that is disabled is disabled everywhere, with the same reason.
//!
//! The widgets never act. They return the id of what was clicked, and the
//! application runs it in one place. That keeps every action reachable from
//! code (a screenshot tour, a test, a script) exactly as from the mouse.
//!
//! # What the application keeps and what the crate keeps
//!
//! The crate stores nothing in the application's state. Which tab is open,
//! which tree folders are expanded and whether the ribbon is folded away live
//! in egui's memory under the widget's id, so a widget can be drawn from
//! `&self` while the application is borrowed for everything else.
//!
//! # Origin
//!
//! The ribbon's fitting rule ([`ribbon::fit`]) and the label wrapping are
//! adapted from SolidCraft (<https://github.com/tangency-labs/solidcraft>,
//! MIT OR Apache-2.0); see `THIRD_PARTY.md`. The rest is written for this
//! crate.

pub mod command;
pub mod finder;
pub mod icon;
pub mod palette;
pub mod ribbon;
pub mod tree;

pub use command::{menu_item, shortcut_pressed, Command, Host, State};
pub use finder::Finder;
pub use icon::Icon;
pub use palette::Palette;
pub use ribbon::{Group, Item, Ribbon, RibbonResponse, Tab};
pub use tree::{Node, Tree, TreeResponse};
