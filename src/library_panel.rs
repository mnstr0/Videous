// SPDX-License-Identifier: GPL-3.0-or-later
// Follows the library panel of Audious (crates/audious-gui/src/library_panel.rs),
// Copyright (c) 2026 mnstr0, Apache-2.0.

//! The library panel: the user's video folders as a tree.
//!
//! A click opens or closes a folder. A double-click on a folder makes a playlist of everything
//! inside it and plays that, and one on a file opens the file. The buttons on a row do the same,
//! or add it to the playlist on screen.
//!
//! While it has the keyboard, W/S or the up and down keys move between the rows, D and A or the
//! right and left keys open and close folders (with Ctrl, the arrow keys do that to all), F or Enter plays, Alt+E or Ctrl+Enter adds to the
//! playlist, and F5 reads the folders again. All other keys do what they always do.
//!
//! Changes on the disk show by themselves, because the system reports them.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::path::Path;
use std::rc::Rc;
use std::time::Duration;

use futures::StreamExt;
use futures::channel::mpsc::UnboundedReceiver;
use gpui::{
	AppContext, Bounds, ClickEvent, Context, Div, Entity, FocusHandle, FontWeight,
	InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent, ParentElement,
	Pixels, Point, Render, ScrollStrategy, Stateful, StatefulInteractiveElement, Styled,
	Subscription, Task, UniformListScrollHandle, WeakEntity, Window, canvas, div, point,
	prelude::FluentBuilder, px, uniform_list,
};

use crate::folder_watch::{Change, FolderWatch};
use crate::library_tree::{Kind, Tree};
use crate::media::{Folder, Stamp};
use crate::menu_bar::action_item;
use crate::state::AppState;
use crate::ui::button::Button;
use crate::ui::menu::PopupMenuItem;
use crate::ui::{ActiveTheme, IconName, Scrollbar, h_flex, v_flex};
use crate::workspace::Workspace;
use crate::{keys, media};

const ROW_HEIGHT: f32 = 26.0;
const HEADER_HEIGHT: f32 = 30.0;
/// How much further to the right a folder's contents are.
const INDENT: f32 = 14.0;
/// Rows deeper than this aren't moved further, so that their names still fit.
const DEEPEST: usize = 10;
/// How long to wait for more changes after the first.
const SETTLE: Duration = Duration::from_millis(200);
/// How often open folders on network drives are checked.
const CHECK_NETWORK_EVERY: Duration = Duration::from_secs(60);
const ROW_GROUP: &str = "library-row";

pub struct LibraryPanel {
	state: Entity<AppState>,
	workspace: WeakEntity<Workspace>,
	/// Has the keyboard while the panel doesn't.
	video_focus: FocusHandle,
	focus: FocusHandle,
	tree: Tree,
	/// What the open folders were like when they were last read. `None` was missing.
	stamps: HashMap<String, Option<Stamp>>,
	/// The folders that are being looked at now, and those that changed again meanwhile.
	checking: HashSet<String>,
	changed_meanwhile: HashSet<String>,
	/// Reports changes. `None` if the system can't.
	watch: Option<FolderWatch>,
	/// Open folders whose changes aren't all reported, such as those on network drives.
	unreported: HashSet<String>,
	regular_check: Option<Task<()>>,
	/// Reads whole libraries. Dropping these stops them from opening their folders.
	expanding: Vec<Task<()>>,
	scroll: UniformListScrollHandle,
	scrollbar_dragging: Rc<Cell<bool>>,
	bounds: Rc<Cell<Bounds<Pixels>>>,
	_subscription: Subscription,
}

impl LibraryPanel {
	pub fn new(
		state: Entity<AppState>,
		workspace: WeakEntity<Workspace>,
		video_focus: FocusHandle,
		cx: &mut Context<Self>,
	) -> Self {
		let subscription = cx.observe(&state, |this, _, cx| this.follow_state(cx));
		let mut panel = Self {
			state,
			workspace,
			video_focus,
			focus: cx.focus_handle(),
			tree: Tree::default(),
			stamps: HashMap::new(),
			checking: HashSet::new(),
			changed_meanwhile: HashSet::new(),
			watch: None,
			unreported: HashSet::new(),
			regular_check: None,
			expanding: Vec::new(),
			scroll: UniformListScrollHandle::new(),
			scrollbar_dragging: Rc::default(),
			bounds: Rc::default(),
			_subscription: subscription,
		};
		match FolderWatch::new() {
			Ok((watch, changes)) => {
				panel.watch = Some(watch);
				Self::follow_changes(changes, cx);
			}
			Err(error) => log::warn!("changes in the library aren't reported: {error}"),
		}
		panel.follow_state(cx);
		panel
	}

	pub fn take_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		window.focus(&self.focus, cx);
		if self.tree.cursor_row().is_none() {
			self.tree.select(0);
		}
		cx.notify();
	}

	pub fn has_focus(&self, window: &Window) -> bool {
		self.focus.is_focused(window)
	}

	/// Whether the panel is in use and shouldn't slide away in full screen.
	pub fn is_busy(&self) -> bool {
		self.scrollbar_dragging.get()
	}

	/// Whether a place in the window is on the panel.
	pub fn contains(&self, place: Point<Pixels>) -> bool {
		self.bounds.get().contains(&place)
	}

	fn follow_state(&mut self, cx: &mut Context<Self>) {
		let libraries = &self.state.read(cx).settings.library_folders;
		if self.tree.libraries() != libraries {
			self.tree.set_libraries(libraries);
			self.read_new(cx);
		}
		// Another file may be playing.
		cx.notify();
	}

	// Reading folders

	/// Reads folders again when the system reports a change in them.
	fn follow_changes(mut changes: UnboundedReceiver<Change>, cx: &mut Context<Self>) {
		cx.spawn(async move |this, cx| {
			while let Some(first) = changes.next().await {
				// Changes often come in groups, such as when several files are moved.
				cx.background_executor().timer(SETTLE).await;
				let mut news = vec![first];
				while let Ok(more) = changes.try_recv() {
					news.push(more);
				}
				let alive = this.update(cx, |this, cx| {
					for change in &news {
						if let Change::Folder(path) = change {
							this.stamps.remove(path);
							if this.checking.contains(path) {
								this.changed_meanwhile.insert(path.clone());
							}
						}
					}
					if news.contains(&Change::Anything) {
						this.check(cx);
					} else {
						this.read_new(cx);
					}
				});
				if alive.is_err() {
					break;
				}
			}
		})
		.detach();
	}

	/// Looks whether any open folder has changed, for what the system may not have reported.
	pub fn check(&mut self, cx: &mut Context<Self>) {
		self.look_at(|_, _| true, cx);
	}

	/// Reads the open folders that aren't read yet, or are known to have changed.
	fn read_new(&mut self, cx: &mut Context<Self>) {
		self.look_at(|this, path| !this.stamps.contains_key(path), cx);
	}

	/// Reads those of the wanted folders that have changed. The window doesn't wait for it,
	/// because a disk may have to start up first. One that doesn't answer holds up no others.
	fn look_at(&mut self, wanted: impl Fn(&Self, &str) -> bool, cx: &mut Context<Self>) {
		let open = self.tree.open_folders();
		let is_open = |path: &String| open.binary_search(path).is_ok();
		// A folder is read again whenever it is opened.
		self.stamps.retain(|path, _| is_open(path));
		self.unreported.retain(is_open);
		if let Some(watch) = &self.watch {
			watch.keep_only(&open);
		}
		for path in open {
			if !wanted(self, &path) || !self.checking.insert(path.clone()) {
				continue;
			}
			let known = self.stamps.get(&path).copied();
			let folder = path.clone();
			let watch = self.watch.clone();
			let reading = cx.background_spawn(async move {
				// In this order, no change can get lost in between.
				let is_reported = watch.is_some_and(|watch| watch.watch(&folder));
				let stamp = media::stamp(&folder);
				let news = (known != Some(stamp)).then(|| (stamp, media::list(&folder)));
				(is_reported, news)
			});
			cx.spawn(async move |this, cx| {
				let (is_reported, news) = reading.await;
				let _ = this.update(cx, |this, cx| this.take(path, is_reported, news, cx));
			})
			.detach();
		}
		self.check_unreported(cx);
	}

	/// Takes what `look_at` found out about a folder.
	fn take(
		&mut self,
		path: String,
		is_reported: bool,
		news: Option<(Option<Stamp>, std::io::Result<Folder>)>,
		cx: &mut Context<Self>,
	) {
		self.checking.remove(&path);
		if is_reported {
			self.unreported.remove(&path);
		} else {
			self.unreported.insert(path.clone());
		}
		let is_new = news.is_some();
		if let Some((stamp, contents)) = news {
			if let Err(error) = &contents {
				log::warn!("cannot read {path}: {error}");
			}
			self.stamps.insert(path.clone(), stamp);
			self.tree.fill(path.clone(), contents.ok());
			cx.notify();
		}
		let changed_again = self.changed_meanwhile.remove(&path);
		if changed_again {
			self.stamps.remove(&path);
		}
		if is_new || changed_again {
			// Folders inside it may be open too.
			self.read_new(cx);
		} else {
			self.check_unreported(cx);
		}
	}

	/// Looks at folders on network drives now and then, but only while one is open. The system
	/// doesn't hear of changes that other computers make there.
	fn check_unreported(&mut self, cx: &mut Context<Self>) {
		if self.unreported.is_empty() {
			self.regular_check = None;
		} else if self.regular_check.is_none() {
			self.regular_check = Some(cx.spawn(async move |this, cx| {
				loop {
					cx.background_executor().timer(CHECK_NETWORK_EVERY).await;
					let checked = this.update(cx, |this, cx| {
						this.look_at(|this, path| this.unreported.contains(path), cx);
					});
					if checked.is_err() {
						break;
					}
				}
			}));
		}
	}

	/// Reads all open folders again, whether they have changed or not.
	fn refresh(&mut self, cx: &mut Context<Self>) {
		self.stamps.clear();
		self.read_new(cx);
	}

	fn open(&mut self, row: usize, cx: &mut Context<Self>) {
		self.tree.open(row);
		self.read_new(cx);
		cx.notify();
	}

	/// Opens every folder of every library. Each library shows once all of it has been read.
	fn expand_all(&mut self, cx: &mut Context<Self>) {
		self.expanding.clear();
		for library in self.tree.libraries().to_vec() {
			let folder = library.clone();
			let reading = cx.background_spawn(async move { media::list_all(&folder) });
			self.expanding.push(cx.spawn(async move |this, cx| {
				let found = reading.await;
				let _ = this.update(cx, |this, cx| {
					let mut folders = Vec::new();
					for (path, stamp, contents) in found {
						if let Err(error) = &contents {
							log::warn!("cannot read {path}: {error}");
						}
						this.stamps.insert(path.clone(), stamp);
						folders.push((path, contents.ok()));
					}
					this.tree.fill_open(&library, folders);
					// Has them watched, and finds what has changed in the meantime.
					this.check(cx);
					cx.notify();
				});
			}));
		}
	}

	fn collapse_all(&mut self, cx: &mut Context<Self>) {
		self.expanding.clear();
		self.tree.close_all();
		self.read_new(cx);
		self.reveal_cursor();
		cx.notify();
	}

	fn toggle(&mut self, row: usize, cx: &mut Context<Self>) {
		if self.tree.rows().get(row).is_some_and(|row| row.open) {
			self.tree.close(row);
			cx.notify();
		} else {
			self.open(row, cx);
		}
	}

	// What rows do

	/// Makes a playlist of a folder and plays it, or opens a file.
	fn play(&mut self, row: usize, cx: &mut Context<Self>) {
		let Some(row) = self.tree.rows().get(row) else {
			return;
		};
		let path = row.spot.path.clone();
		let is_file = row.kind == Kind::File;
		self.state.update(cx, |state, cx| {
			if is_file {
				state.open(vec![path], cx);
			} else {
				state.play_folder(path, cx);
			}
		});
	}

	/// Makes a playlist of a folder without playing it.
	fn make_playlist(&mut self, row: usize, cx: &mut Context<Self>) {
		if let Some(row) = self.tree.rows().get(row) {
			let path = row.spot.path.clone();
			self.state
				.update(cx, |state, cx| state.add_folder(path, cx));
		}
	}

	fn add_to_playlist(&mut self, row: usize, cx: &mut Context<Self>) {
		if let Some(row) = self.tree.rows().get(row) {
			let paths = vec![row.spot.path.clone()];
			self.state
				.update(cx, |state, cx| state.add(paths, usize::MAX, cx));
		}
	}

	// Keyboard

	fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
		if self.has_focus(window) && self.run_key(&keys::text(&event.keystroke), window, cx) {
			// Most of these keys mean something else in the rest of the window.
			cx.stop_propagation();
			cx.notify();
		}
	}

	/// Returns whether the key does something here.
	fn run_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
		if let Some(distance) = self.distance(key) {
			self.tree.move_cursor(distance);
			self.reveal_cursor();
			return true;
		}
		let cursor = self.tree.cursor_row();
		match key {
			"f5" => self.refresh(cx),
			"ctrl-right" => self.expand_all(cx),
			"ctrl-left" => self.collapse_all(cx),
			// There it leaves full screen.
			"escape" if window.is_fullscreen() => return false,
			"escape" => window.focus(&self.video_focus, cx),
			"d" | "right" => {
				if let Some(row) = cursor {
					if self.tree.rows()[row].open {
						// Go on to the first thing inside.
						if self.tree.parent(row + 1) == Some(row) {
							self.tree.select(row + 1);
							self.reveal_cursor();
						}
					} else {
						self.open(row, cx);
					}
				}
			}
			"a" | "left" => {
				if let Some(row) = cursor {
					if self.tree.rows()[row].open {
						self.tree.close(row);
					} else if let Some(parent) = self.tree.parent(row) {
						self.tree.select(parent);
						self.reveal_cursor();
					}
				}
			}
			"f" | "enter" => {
				if let Some(row) = cursor {
					self.play(row, cx);
				}
			}
			"alt-e" | "ctrl-enter" => {
				if let Some(row) = cursor {
					self.add_to_playlist(row, cx);
				}
			}
			_ => return false,
		}
		true
	}

	/// How many rows a key moves down, if it moves at all.
	fn distance(&self, key: &str) -> Option<isize> {
		let height = f32::from(self.scroll.0.borrow().base_handle.bounds().size.height);
		let page = (height / ROW_HEIGHT - 1.0).max(1.0) as isize;
		let all = isize::try_from(self.tree.rows().len()).unwrap_or(0);
		Some(match key {
			"w" | "up" => -1,
			"s" | "down" => 1,
			"pageup" => -page,
			"pagedown" => page,
			"home" => -all,
			"end" => all,
			_ => return None,
		})
	}

	fn reveal_cursor(&self) {
		if let Some(row) = self.tree.cursor_row() {
			self.scroll.scroll_to_item(row, ScrollStrategy::Nearest);
		}
	}

	// Mouse

	fn click(
		&mut self,
		row: usize,
		event: &ClickEvent,
		window: &mut Window,
		cx: &mut Context<Self>,
	) {
		window.focus(&self.focus, cx);
		self.tree.select(row);
		match event.click_count() {
			1 => self.toggle(row, cx),
			2 => {
				// The first click has opened or closed the folder. This undoes that.
				self.toggle(row, cx);
				self.play(row, cx);
			}
			_ => {}
		}
		cx.notify();
	}

	fn open_row_menu(
		&mut self,
		row: usize,
		event: &MouseDownEvent,
		window: &mut Window,
		cx: &mut Context<Self>,
	) {
		cx.stop_propagation();
		window.focus(&self.focus, cx);
		self.tree.select(row);
		cx.notify();
		let Some(chosen) = self.tree.rows().get(row) else {
			return;
		};
		let (path, kind) = (chosen.spot.path.clone(), chosen.kind);
		let play = if kind == Kind::File {
			"Play"
		} else {
			"Play as Playlist"
		};
		// The rows may change while the menu is open, but the cursor stays on this one.
		let on_cursor = |act: fn(&mut Self, usize, &mut Context<Self>)| {
			move |this: &mut Self, cx: &mut Context<Self>| {
				if let Some(row) = this.tree.cursor_row() {
					act(this, row, cx);
				}
			}
		};
		let mut groups = vec![
			vec![
				Self::item(play, "f", cx, on_cursor(Self::play)),
				Self::item(
					"Add to Playlist",
					"alt-e",
					cx,
					on_cursor(Self::add_to_playlist),
				),
			],
			vec![
				Self::item("Show in File Manager", "", cx, {
					let path = path.clone();
					move |_, cx| cx.reveal_path(Path::new(&path))
				}),
				Self::item("Refresh", "f5", cx, Self::refresh),
			],
		];
		if kind != Kind::File {
			let make = Self::item("New Playlist", "", cx, on_cursor(Self::make_playlist));
			groups[0].insert(1, make);
		}
		if kind == Kind::Library {
			groups.push(vec![Self::item(
				"Remove from Library",
				"",
				cx,
				move |this, cx| {
					this.state.update(cx, |state, cx| {
						state.change_settings(|settings| settings.remove_library(&path), cx);
					});
				},
			)]);
		}
		self.show_menu(groups, event.position, window, cx);
	}

	fn open_panel_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let add = action_item(self.state.read(cx), &self.workspace, "addLibrary");
		let is_empty = self.tree.rows().is_empty();
		let groups = vec![
			vec![add],
			vec![
				Self::item("Expand All Folders", "ctrl-right", cx, Self::expand_all)
					.disabled(is_empty),
				Self::item("Collapse All Folders", "ctrl-left", cx, Self::collapse_all)
					.disabled(is_empty),
			],
		];
		let top = self.bounds.get().top() + px(HEADER_HEIGHT);
		let position = point(window.mouse_position().x - px(12.0), top);
		self.show_menu(groups, position, window, cx);
	}

	fn show_menu(
		&self,
		groups: Vec<Vec<PopupMenuItem>>,
		position: Point<Pixels>,
		window: &mut Window,
		cx: &mut Context<Self>,
	) {
		let _ = self.workspace.update(cx, |workspace, cx| {
			workspace.show_menu(groups, position, window, cx);
		});
	}

	/// A menu entry that does something with this panel.
	fn item(
		label: &'static str,
		keys: &'static str,
		cx: &Context<Self>,
		run: impl Fn(&mut Self, &mut Context<Self>) + 'static,
	) -> PopupMenuItem {
		let this = cx.entity().downgrade();
		PopupMenuItem::new(label)
			.keys((!keys.is_empty()).then(|| keys::label(keys)))
			.on_click(move |_, cx| {
				let _ = this.update(cx, |this, cx| run(this, cx));
			})
	}

	// Drawing

	fn add_button(&self, cx: &Context<Self>) -> Button {
		let workspace = self.workspace.clone();
		let text = self.state.read(cx).action_text("addLibrary");
		Button::new("add-library")
			.label(text)
			.outline()
			.small()
			.on_click(move |_, window, cx| {
				let _ = workspace.update(cx, |workspace, cx| {
					workspace.trigger("addLibrary", window, cx);
				});
			})
	}

	fn render_header(&self, cx: &mut Context<Self>) -> Div {
		let theme = cx.theme();
		// A tooltip would cover the menu that the button opens.
		let menu_is_open = self
			.workspace
			.upgrade()
			.is_some_and(|workspace| workspace.read(cx).has_menu());
		h_flex()
			.flex_none()
			.h(px(HEADER_HEIGHT))
			.pl_3()
			.pr_1()
			.border_b_1()
			.border_color(theme.border)
			.text_xs()
			.font_weight(FontWeight::SEMIBOLD)
			.text_color(theme.muted_foreground)
			.child(div().flex_1().child("LIBRARY"))
			.child(
				Button::new("refresh-library")
					.icon(IconName::Refresh)
					.ghost()
					.small()
					.disabled(self.tree.rows().is_empty())
					.when(!menu_is_open, |button| button.tooltip("Refresh (F5)"))
					.on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
			)
			.child(
				Button::new("library-menu")
					.icon(IconName::Ellipsis)
					.ghost()
					.small()
					.when(!menu_is_open, |button| button.tooltip("Library Menu"))
					.on_click(cx.listener(|this, _, window, cx| {
						this.open_panel_menu(window, cx);
					})),
			)
	}

	fn render_row(&self, index: usize, has_focus: bool, cx: &mut Context<Self>) -> Stateful<Div> {
		let theme = cx.theme().clone();
		// The list may have become shorter since its rows were counted.
		let Some(row) = self.tree.rows().get(index) else {
			return h_flex().id("gone");
		};
		let is_file = row.kind == Kind::File;
		let has_cursor = has_focus && self.tree.cursor_row() == Some(index);
		let player = &self.state.read(cx).player;
		// The file that plays, or the closed folders that it is in.
		let plays = player.has_file()
			&& !row.open
			&& media::is_inside(&player.path, &row.spot.path, is_file);
		let color = if plays {
			theme.primary
		} else {
			theme.foreground
		};
		let chevron = (!is_file).then_some(if row.open {
			IconName::ChevronDown
		} else {
			IconName::ChevronRight
		});
		let back = if has_cursor {
			theme.list_active
		} else {
			theme.list_hover
		};
		let button = |id: &'static str, icon, tip: &'static str| {
			Button::new((id, index))
				.icon(icon)
				.ghost()
				.xsmall()
				.tooltip(tip)
				// Pressing it shouldn't also press the row.
				.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
		};
		let (play_tip, add_tip) = if is_file {
			("Play", "Add to Playlist")
		} else {
			("Play as Playlist", "New Playlist")
		};
		// They lie over the end of the name, which has the whole width without them.
		let buttons =
			div()
				.absolute()
				.top_0()
				.right_0()
				.h_full()
				.bg(theme.background)
				.invisible()
				.group_hover(ROW_GROUP, |buttons| buttons.visible())
				.when(has_cursor, |buttons| buttons.visible())
				.child(
					h_flex()
						.h_full()
						.pl_1()
						// Beside the scroll bar.
						.pr_3()
						.bg(back)
						.child(button("library-play", IconName::Play, play_tip).on_click(
							cx.listener(move |this, _, _, cx| {
								cx.stop_propagation();
								this.play(index, cx);
							}),
						))
						.child(button("library-add", IconName::Plus, add_tip).on_click(
							cx.listener(move |this, _, _, cx| {
								cx.stop_propagation();
								if is_file {
									this.add_to_playlist(index, cx);
								} else {
									this.make_playlist(index, cx);
								}
							}),
						)),
				);

		h_flex()
			.id(("library-row", index))
			.group(ROW_GROUP)
			.relative()
			.h(px(ROW_HEIGHT))
			.w_full()
			.pl(px(8.0 + INDENT * row.depth.min(DEEPEST) as f32))
			.pr_3()
			.gap_1()
			.text_sm()
			.text_color(color)
			.map(|line| {
				if has_cursor {
					line.bg(back)
				} else {
					line.hover(|line| line.bg(back))
				}
			})
			.child(
				div()
					.flex_none()
					.w(px(16.0))
					.text_color(theme.muted_foreground)
					.children(chevron),
			)
			.child(
				div()
					.flex_1()
					.min_w_0()
					.truncate()
					.when(row.kind == Kind::Library, |name| {
						name.font_weight(FontWeight::MEDIUM)
					})
					.child(row.name.clone()),
			)
			.when(!row.note.is_empty(), |line| {
				line.child(
					div()
						.flex_none()
						// Clear of the buttons.
						.mr(px(44.0))
						.text_xs()
						.text_color(theme.muted_foreground)
						.child(row.note),
				)
			})
			.child(buttons)
			.on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
				this.click(index, event, window, cx);
			}))
			.on_mouse_down(
				MouseButton::Right,
				cx.listener(move |this, event: &MouseDownEvent, window, cx| {
					this.open_row_menu(index, event, window, cx);
				}),
			)
	}
}

impl Render for LibraryPanel {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		let theme = cx.theme().clone();
		let has_focus = self.has_focus(window);
		let bounds = self.bounds.clone();
		let measure = canvas(move |area, _, _| bounds.set(area), |_, (), _, _| {})
			.absolute()
			.size_full();
		let count = self.tree.rows().len();
		let panel = v_flex()
			.id("library-panel")
			.key_context("Library")
			.track_focus(&self.focus)
			.relative()
			.size_full()
			.bg(theme.background)
			.on_key_down(cx.listener(Self::key_down))
			.child(measure)
			.child(self.render_header(cx));
		if count == 0 {
			return panel.child(
				v_flex()
					.flex_1()
					.min_h_0()
					.overflow_hidden()
					.px_4()
					.gap_3()
					.items_center()
					.justify_center()
					.text_sm()
					.text_center()
					.text_color(theme.muted_foreground)
					.child("Add the folders that your videos are in")
					.child(self.add_button(cx)),
			);
		}
		panel.child(
			div()
				.relative()
				.flex_1()
				.min_h_0()
				.child(
					uniform_list(
						"library-rows",
						count,
						cx.processor(move |this, range: Range<usize>, _, cx| {
							range
								.map(|index| this.render_row(index, has_focus, cx))
								.collect::<Vec<_>>()
						}),
					)
					.track_scroll(&self.scroll)
					.size_full(),
				)
				.child(Scrollbar::new(
					"library-scrollbar",
					&self.scroll,
					&self.scrollbar_dragging,
				)),
		)
	}
}
