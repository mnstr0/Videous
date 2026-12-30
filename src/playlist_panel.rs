// SPDX-FileCopyrightText: 2023 George Florea Bănuș <georgefb899@gmail.com>
// SPDX-FileCopyrightText: 2025 Muhammet Sadık Uğursoy <sadikugursoy@gmail.com>
// SPDX-License-Identifier: GPL-3.0-or-later
// The menus follow Haruna's (src/Playlist/Playlist.qml, PlaylistItemContextMenu.qml,
// PlaylistTabDelegate.qml and PlaylistTabBar.qml). Dragging follows Audious
// (crates/audious-gui/src/playlist_view.rs).

//! The playlists: tabs at the top, the files of the chosen one below.
//!
//! While it has the keyboard, W/S or the up and down keys move between the files (with Shift
//! they select a range), F or Enter plays, Q/E switch tabs, X or Delete removes files from the
//! list, Alt+Shift+W/S move them, and Ctrl+F searches. All other keys do what they always do.

use std::cell::Cell;
use std::collections::HashSet;
use std::path::Path;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
	App, AppContext, Bounds, ClipboardItem, Context, DispatchPhase, Entity, FocusHandle, Focusable,
	FontWeight, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
	MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, Point, Render, ScrollStrategy,
	SharedString, Styled, Subscription, UniformListScrollHandle, WeakEntity, Window, canvas, div,
	point, prelude::FluentBuilder, px, relative, uniform_list,
};

use crate::menu_bar::action_item;
use crate::playlist::{Playlist, Select};
use crate::playlists::file_name;
use crate::state::AppState;
use crate::ui::button::Button;
use crate::ui::menu::PopupMenuItem;
use crate::ui::text_input::{Input, InputEvent, InputState, MoveDown};
use crate::ui::{
	ActiveTheme, DRAG_THRESHOLD, Icon, IconName, MAX_EDGE_SCROLL_STEP, Scrollbar, Tab, TabBar,
	edge_scroll_speed, h_flex, scrolled_by, v_flex,
};
use crate::workspace::Workspace;
use crate::{ask, format, keys, media, sort_dialog};

/// Headings are as high as files, because GPUI's fast list needs that.
const ROW_HEIGHT: f32 = 28.0;
const TABS_HEIGHT: f32 = 30.0;
/// What the simple sort menu offers. The dialog has more.
const SORT_FIELDS: [&str; 8] = [
	"name",
	"title",
	"duration",
	"date",
	"size",
	"track",
	"sampleRate",
	"bitrate",
];

/// A line of the list.
#[derive(Debug, PartialEq)]
enum Line {
	/// Above files that belong together.
	Heading(SharedString),
	/// A file: its row, and its index in `Playlist::items`.
	File { row: usize, index: usize },
}

fn lines(list: &Playlist) -> Vec<Line> {
	let mut lines = Vec::new();
	let mut heading = "";
	for (row, index) in list.shown().into_iter().enumerate() {
		let next = list.items[index].heading.as_str();
		if next != heading && !next.is_empty() {
			lines.push(Line::Heading(next.to_owned().into()));
		}
		heading = next;
		lines.push(Line::File { row, index });
	}
	lines
}

/// The gap between rows that is closest to a height in the list, from 0 to `count`.
fn gap_at(height: f32, count: usize) -> usize {
	(height / ROW_HEIGHT).round().clamp(0.0, count as f32) as usize
}

/// The left button went down on a row. It becomes a drag when the mouse moves far enough.
struct Press {
	row: usize,
	start: f32,
	mouse: f32,
	dragging: bool,
	/// Pressing one of several selected files may start to drag them all, so selecting only
	/// that one has to wait for the release.
	select_later: bool,
}

/// What the list showed last, to notice what is new.
#[derive(Default, PartialEq)]
struct Seen {
	tab: String,
	cursor: Option<i64>,
	playing: Option<i64>,
}

pub struct PlaylistPanel {
	state: Entity<AppState>,
	workspace: WeakEntity<Workspace>,
	/// Has the keyboard while no part of the panel has it.
	video_focus: FocusHandle,
	focus: FocusHandle,
	scroll: UniformListScrollHandle,
	scrollbar_dragging: Rc<Cell<bool>>,
	bounds: Rc<Cell<Bounds<Pixels>>>,
	search: Entity<InputState>,
	searching: bool,
	press: Option<Press>,
	/// The height of the mouse while files from another program are over the panel.
	drop: Option<f32>,
	last_edge_scroll: Option<Instant>,
	seen: Seen,
	/// An item to scroll to when the list is drawn next.
	reveal: Option<(i64, ScrollStrategy)>,
	_subscriptions: Vec<Subscription>,
}

impl PlaylistPanel {
	pub fn new(
		state: Entity<AppState>,
		workspace: WeakEntity<Workspace>,
		video_focus: FocusHandle,
		window: &mut Window,
		cx: &mut Context<Self>,
	) -> Self {
		let search = cx.new(|cx| InputState::new(cx).placeholder("Search this playlist"));
		let subscriptions = vec![
			cx.observe_in(&state, window, |this, _, window, cx| {
				this.follow_state(window, cx);
			}),
			cx.subscribe_in(&search, window, |this, _, event, window, cx| match event {
				InputEvent::Change => this.search_typed(cx),
				InputEvent::PressEnter { .. } => this.finish_search(window, cx),
				InputEvent::Escape => this.close_search(window, cx),
			}),
		];
		let mut panel = Self {
			state,
			workspace,
			video_focus,
			focus: cx.focus_handle(),
			scroll: UniformListScrollHandle::new(),
			scrollbar_dragging: Rc::default(),
			bounds: Rc::default(),
			search,
			searching: false,
			press: None,
			drop: None,
			last_edge_scroll: None,
			seen: Seen::default(),
			reveal: None,
			_subscriptions: subscriptions,
		};
		panel.follow_state(window, cx);
		panel
	}

	pub fn focus_list(&self, window: &mut Window, cx: &mut App) {
		window.focus(&self.focus, cx);
	}

	/// Whether the list has the keyboard, not the search field.
	pub fn list_has_focus(&self, window: &Window) -> bool {
		self.focus.is_focused(window)
	}

	pub fn has_focus(&self, window: &Window, cx: &App) -> bool {
		self.list_has_focus(window) || self.is_typing(window, cx)
	}

	fn is_typing(&self, window: &Window, cx: &App) -> bool {
		self.search.focus_handle(cx).is_focused(window)
	}

	/// Whether the panel is in use and shouldn't slide away in full screen.
	pub fn is_busy(&self, window: &Window, cx: &App) -> bool {
		self.press.is_some() || self.drop.is_some() || self.is_typing(window, cx)
	}

	/// Keeps the rows that the keyboard is on, or that starts playing, in view.
	fn follow_state(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let list = self.state.read(cx).playlist();
		let seen = Seen {
			tab: list.name.clone(),
			cursor: list.cursor_item().map(|item| item.id),
			playing: list.playing_item().map(|item| item.id),
		};
		let search = list.search().to_owned();
		if seen != self.seen {
			let moved_to = if seen.tab != self.seen.tab {
				self.scroll.scroll_to_item(0, ScrollStrategy::Top);
				seen.playing
			} else if seen.playing != self.seen.playing {
				seen.playing
			} else {
				seen.cursor
			};
			if let Some(id) = moved_to {
				self.reveal = Some((id, ScrollStrategy::Nearest));
			}
			self.seen = seen;
		}
		// Other playlists have searches of their own.
		self.searching = !search.is_empty() || self.is_typing(window, cx);
		if self.search.read(cx).value() != search {
			self.search
				.update(cx, |field, cx| field.set_value(&search, cx));
		}
		cx.notify();
	}

	// Searching

	fn open_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		self.searching = true;
		self.search.update(cx, |field, cx| {
			field.select_all(cx);
			field.focus(window, cx);
		});
		cx.notify();
	}

	fn search_typed(&mut self, cx: &mut Context<Self>) {
		let text = self.search.read(cx).value().to_owned();
		if self.state.read(cx).playlist().search() != text {
			self.browse(|list| list.set_search(text), cx);
			self.scroll.scroll_to_item(0, ScrollStrategy::Top);
		}
	}

	/// The keyboard goes to what was found.
	fn finish_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		self.focus_list(window, cx);
		if self.state.read(cx).playlist().cursor_row().is_none() {
			self.browse(|list| list.select(0, Select::Only), cx);
		}
	}

	fn close_search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		self.focus_list(window, cx);
		self.searching = false;
		self.browse(|list| list.set_search(String::new()), cx);
		// All files are back, so keep showing the chosen one.
		let list = self.state.read(cx).playlist();
		let item = list.cursor_item().or(list.playing_item());
		self.reveal = item.map(|item| (item.id, ScrollStrategy::Center));
		cx.notify();
	}

	// Short names for changes to the playlist on screen

	fn edit(&self, change: impl FnOnce(&mut Playlist), cx: &mut Context<Self>) {
		self.state
			.update(cx, |state, cx| state.edit_playlist(change, cx));
	}

	fn browse(&self, change: impl FnOnce(&mut Playlist), cx: &mut Context<Self>) {
		self.state
			.update(cx, |state, cx| state.browse_playlist(change, cx));
	}

	/// Shows the playlist and row that plays.
	fn show_playing(&mut self, cx: &mut Context<Self>) {
		self.state.update(cx, |state, cx| {
			let active = state.library.active;
			state.show_tab(active, cx);
		});
		let list = self.state.read(cx).playlist();
		let playing = list.playing_item().map(|item| item.id);
		// So that `follow_state` finds nothing new.
		self.seen = Seen {
			tab: list.name.clone(),
			cursor: list.cursor_item().map(|item| item.id),
			playing,
		};
		self.reveal = playing.map(|id| (id, ScrollStrategy::Center));
		cx.notify();
	}

	// Tabs

	fn ask_for_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let start = self.state.read(cx).library.free_name("New Playlist");
		let name = ask::Name {
			title: "New Playlist",
			selected: start.len(),
			start,
			is_current: false,
		};
		let (check, create) = (self.state.clone(), self.state.clone());
		ask::name(
			name,
			move |name, cx| check.read(cx).library.is_free(name),
			move |name, _, cx| {
				create.update(cx, |state, cx| {
					state.library.create(name);
					state.playlists_changed(cx);
				});
			},
			window,
			cx,
		);
	}

	fn ask_to_rename_tab(&mut self, tab: usize, window: &mut Window, cx: &mut Context<Self>) {
		let Some(start) = self.tab_name(tab, cx) else {
			return;
		};
		let name = ask::Name {
			title: "Rename Playlist",
			selected: start.len(),
			start,
			is_current: true,
		};
		let (check, rename) = (self.state.clone(), self.state.clone());
		ask::name(
			name,
			move |name, cx| check.read(cx).library.is_free(name),
			move |name, _, cx| {
				rename.update(cx, |state, cx| {
					state.library.rename(tab, name);
					state.playlists_changed(cx);
				});
			},
			window,
			cx,
		);
	}

	fn ask_to_remove_tab(&mut self, tab: usize, window: &mut Window, cx: &mut Context<Self>) {
		let Some(name) = self.tab_name(tab, cx) else {
			return;
		};
		let state = self.state.clone();
		ask::confirm(
			"Remove Playlist",
			format!("Remove the playlist “{name}”? The videos themselves stay on your disk."),
			"Remove",
			move |_, cx| state.update(cx, |state, cx| state.remove_tab(tab, cx)),
			window,
			cx,
		);
	}

	/// The name of a tab that can be changed, which the first one can't.
	fn tab_name(&self, tab: usize, cx: &App) -> Option<String> {
		let lists = &self.state.read(cx).library.lists;
		(tab > 0).then(|| lists.get(tab).map(|list| list.name.clone()))?
	}

	fn ask_to_clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let name = &self.state.read(cx).playlist().name;
		let question = format!(
			"Take all files off the playlist “{name}”? The videos themselves stay on your disk."
		);
		let state = self.state.clone();
		ask::confirm(
			"Clear Playlist",
			question,
			"Clear",
			move |_, cx| state.update(cx, |state, cx| state.edit_playlist(Playlist::clear, cx)),
			window,
			cx,
		);
	}

	// Files on disk

	/// The selected files. The same file can be in the list twice, but is here only once.
	fn selected_files(&self, cx: &App) -> Vec<String> {
		let mut seen = HashSet::new();
		let mut paths = self.state.read(cx).playlist().selected_paths();
		paths.retain(|path| seen.insert(path.clone()));
		paths
	}

	fn copy(&self, names_only: bool, cx: &mut Context<Self>) {
		let paths = self.state.read(cx).playlist().selected_paths();
		let shown = |path: &String| {
			if names_only {
				file_name(path).to_owned()
			} else {
				path.clone()
			}
		};
		let text = paths.iter().map(shown).collect::<Vec<_>>().join("\n");
		cx.write_to_clipboard(ClipboardItem::new_string(text));
	}

	/// Shows the first selected file of each folder. The desktop opens a window for each.
	fn show_in_file_manager(&self, cx: &mut Context<Self>) {
		let mut folders = HashSet::new();
		for path in self.selected_files(cx) {
			let folder = path[..path.len() - file_name(&path).len()].to_owned();
			if folders.insert(folder) {
				cx.reveal_path(Path::new(&path));
			}
		}
	}

	fn ask_to_rename_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let Some(path) = self.selected_files(cx).into_iter().next() else {
			return;
		};
		let start = file_name(&path).to_owned();
		let name = ask::Name {
			title: "Rename File",
			// Without its ending.
			selected: start
				.rfind('.')
				.filter(|dot| *dot > 0)
				.unwrap_or(start.len()),
			start,
			is_current: true,
		};
		let state = self.state.clone();
		ask::name(
			name,
			|name, _| !name.contains('/') && name != "." && name != "..",
			move |name, _, cx| {
				state.update(cx, |state, cx| state.rename_file(&path, name, cx));
			},
			window,
			cx,
		);
	}

	fn ask_to_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let paths = self.selected_files(cx);
		let what = match paths.as_slice() {
			[] => return,
			[path] => format!("“{}”", file_name(path)),
			_ => format!("{} files", paths.len()),
		};
		let state = self.state.clone();
		ask::confirm(
			"Move to Trash",
			format!("Move {what} from your disk to the trash?"),
			"Move to Trash",
			move |_, cx| {
				let paths = paths.clone();
				state.update(cx, |state, cx| state.trash_files(paths, cx));
			},
			window,
			cx,
		);
	}

	// Keyboard

	fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
		if self.list_has_focus(window) && self.run_key(&event.keystroke, window, cx) {
			// Most of these keys mean something else in the rest of the window.
			cx.stop_propagation();
		}
	}

	/// Returns whether the key does something here.
	fn run_key(
		&mut self,
		key: &gpui::Keystroke,
		window: &mut Window,
		cx: &mut Context<Self>,
	) -> bool {
		let key = keys::text(key);
		let (name, how) = match key.strip_prefix("shift-") {
			Some(name) => (name, Select::Range),
			None => (key.as_str(), Select::Only),
		};
		if let Some(distance) = self.distance(name, cx) {
			self.browse(|list| list.move_cursor(distance, how), cx);
			return true;
		}
		let visible = self.state.read(cx).library.visible;
		match key.as_str() {
			"f" | "enter" => {
				let cursor = self.state.read(cx).playlist().cursor_row();
				if let Some(row) = cursor {
					self.state.update(cx, |state, cx| state.play_row(row, cx));
				}
			}
			"q" | "e" => self
				.state
				.update(cx, |state, cx| state.change_tab(key == "e", cx)),
			"x" | "delete" => self.edit(Playlist::remove_selected, cx),
			"f2" => self.ask_to_rename_tab(visible, window, cx),
			"escape" if self.searching => self.close_search(window, cx),
			// There it leaves full screen.
			"escape" if window.is_fullscreen() => return false,
			"escape" => window.focus(&self.video_focus, cx),
			"ctrl-a" => self.browse(|list| list.select_all(true), cx),
			"ctrl-f" => self.open_search(window, cx),
			"ctrl-t" => self.ask_for_new_tab(window, cx),
			"ctrl-w" => self.ask_to_remove_tab(visible, window, cx),
			"alt-shift-w" | "alt-shift-s" => {
				self.edit(|list| list.move_selected(key == "alt-shift-s"), cx);
			}
			_ => return false,
		}
		true
	}

	/// How many rows a key moves down, if it moves at all.
	fn distance(&self, key: &str, cx: &App) -> Option<isize> {
		let height = f32::from(self.view().size.height);
		let page = (height / ROW_HEIGHT - 1.0).max(1.0) as isize;
		let all = isize::try_from(self.state.read(cx).playlist().items.len()).unwrap_or(0);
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

	// Mouse

	/// Where the list is in the window.
	fn view(&self) -> Bounds<Pixels> {
		self.scroll.0.borrow().base_handle.bounds()
	}

	fn press_row(
		&mut self,
		row: usize,
		event: &MouseDownEvent,
		window: &mut Window,
		cx: &mut Context<Self>,
	) {
		cx.stop_propagation();
		self.focus_list(window, cx);
		let list = self.state.read(cx).playlist();
		let is_selected = list
			.index_at(row)
			.is_some_and(|index| list.items[index].selected);
		if event.button == MouseButton::Right {
			if !is_selected {
				self.browse(|list| list.select(row, Select::Only), cx);
			}
			self.open_row_menu(Some(row), event.position, window, cx);
			return;
		}
		if event.click_count == 2 {
			self.state.update(cx, |state, cx| state.play_row(row, cx));
			return;
		}
		let how = if event.modifiers.shift {
			Select::Range
		} else if event.modifiers.control {
			Select::Toggle
		} else {
			Select::Only
		};
		let select_later = is_selected && matches!(how, Select::Only);
		if !select_later {
			self.browse(|list| list.select(row, how), cx);
		}
		let y = f32::from(event.position.y);
		self.press = Some(Press {
			row,
			start: y,
			mouse: y,
			dragging: false,
			select_later,
		});
	}

	/// A click beside the files.
	fn press_empty(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
		self.focus_list(window, cx);
		self.browse(|list| list.select_all(false), cx);
		if event.button == MouseButton::Right {
			self.open_row_menu(None, event.position, window, cx);
		}
	}

	fn mouse_moved(&mut self, event: &MouseMoveEvent, cx: &mut Context<Self>) {
		let Some(press) = &mut self.press else {
			return;
		};
		if event.pressed_button != Some(MouseButton::Left) {
			// It was let go where we didn't hear of it.
			self.press = None;
			cx.notify();
			return;
		}
		press.mouse = event.position.y.into();
		let far = (press.mouse - press.start).abs() >= DRAG_THRESHOLD;
		if !press.dragging && far {
			press.dragging = self.state.read(cx).playlist().can_move();
		}
		if press.dragging {
			cx.notify();
		}
	}

	fn mouse_released(&mut self, cx: &mut Context<Self>) {
		let Some(press) = self.press.take() else {
			return;
		};
		if press.dragging {
			let gap = self.gap_under(press.mouse, cx);
			self.edit(|list| list.move_selected_to(gap), cx);
		} else if press.select_later {
			self.browse(|list| list.select(press.row, Select::Only), cx);
		}
	}

	/// The gap between rows that is closest to a height in the window. This only makes sense
	/// while rows can be moved, so there are no headings between them.
	fn gap_under(&self, y: f32, cx: &App) -> usize {
		let handle = self.scroll.0.borrow().base_handle.clone();
		let top = handle.bounds().top() + handle.offset().y;
		let count = self.state.read(cx).playlist().items.len();
		gap_at(y - f32::from(top), count)
	}

	/// The height of whatever is dragged over the list.
	fn dragged(&self) -> Option<f32> {
		let rows = self.press.as_ref().filter(|press| press.dragging);
		rows.map(|press| press.mouse).or(self.drop)
	}

	/// Follows files from another program. Without a place, they have left the panel.
	pub fn files_dragged(&mut self, y: Option<Pixels>, cx: &mut Context<Self>) {
		let y = y.map(f32::from);
		if self.drop != y {
			self.drop = y;
			cx.notify();
		}
	}

	pub fn files_dropped(&mut self, paths: Vec<String>, y: Pixels, cx: &mut Context<Self>) {
		self.drop = None;
		let list = self.state.read(cx).playlist();
		let at_end = y < self.view().top() || !list.can_move();
		let row = if at_end {
			usize::MAX
		} else {
			self.gap_under(y.into(), cx)
		};
		self.state.update(cx, |state, cx| state.add(paths, row, cx));
	}

	/// Whether a place in the window is on the panel.
	pub fn contains(&self, place: Point<Pixels>) -> bool {
		self.bounds.get().contains(&place)
	}

	/// Scrolls while something is dragged to the upper or lower end. Returns whether to go on
	/// with the next frame.
	fn edge_scroll(&mut self) -> bool {
		let view = self.view();
		let speed = self.dragged().map_or(0.0, |y| {
			edge_scroll_speed(y, view.top().into(), view.bottom().into())
		});
		if speed == 0.0 {
			self.last_edge_scroll = None;
			return false;
		}
		// The first frame only starts the clock.
		let now = Instant::now();
		let last = self.last_edge_scroll.replace(now);
		let seconds = last
			.map_or(0.0, |last| now.duration_since(last).as_secs_f32())
			.min(MAX_EDGE_SCROLL_STEP);
		let handle = self.scroll.0.borrow().base_handle.clone();
		let offset = handle.offset();
		let before = f32::from(offset.y);
		let after = scrolled_by(before, speed * seconds, handle.max_offset().y.into());
		handle.set_offset(point(offset.x, px(after)));
		after != before || last.is_none()
	}

	// Menus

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
		run: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
	) -> PopupMenuItem {
		let this = cx.entity().downgrade();
		PopupMenuItem::new(label)
			.keys((!keys.is_empty()).then(|| keys::label(keys)))
			.on_click(move |window, cx| {
				let _ = this.update(cx, |this, cx| run(this, window, cx));
			})
	}

	fn open_row_menu(
		&mut self,
		row: Option<usize>,
		position: Point<Pixels>,
		window: &mut Window,
		cx: &mut Context<Self>,
	) {
		let state = self.state.read(cx);
		let list = state.playlist();
		let selected = list.items.iter().filter(|item| item.selected).count();
		let (none, can_move) = (selected == 0, list.can_move());
		let plays = state.library.lists[state.library.active]
			.playing_item()
			.is_some();
		let groups = vec![
			vec![
				Self::item("Play", "f", cx, move |this, _, cx| {
					if let Some(row) = row {
						this.state.update(cx, |state, cx| state.play_row(row, cx));
					}
				})
				.disabled(row.is_none()),
			],
			vec![
				Self::item("Select All", "ctrl-a", cx, |this, _, cx| {
					this.browse(|list| list.select_all(true), cx);
				}),
				Self::item("Invert Selection", "", cx, |this, _, cx| {
					this.browse(Playlist::invert_selection, cx);
				}),
				Self::item("Scroll to Playing File", "", cx, |this, _, cx| {
					this.show_playing(cx);
				})
				.disabled(!plays),
			],
			vec![
				Self::item("Move Up", "alt-shift-w", cx, |this, _, cx| {
					this.edit(|list| list.move_selected(false), cx);
				})
				.disabled(none || !can_move),
				Self::item("Move Down", "alt-shift-s", cx, |this, _, cx| {
					this.edit(|list| list.move_selected(true), cx);
				})
				.disabled(none || !can_move),
				Self::item("Remove from Playlist", "x", cx, |this, _, cx| {
					this.edit(Playlist::remove_selected, cx);
				})
				.disabled(none),
			],
			vec![
				Self::item("Show in File Manager", "", cx, |this, _, cx| {
					this.show_in_file_manager(cx);
				})
				.disabled(none),
				Self::item("Copy Name", "", cx, |this, _, cx| this.copy(true, cx)).disabled(none),
				Self::item("Copy Path", "", cx, |this, _, cx| this.copy(false, cx)).disabled(none),
				Self::item("Read Details Again", "", cx, |this, _, cx| {
					this.edit(Playlist::refresh_selected, cx);
				})
				.disabled(none),
			],
			vec![
				Self::item("Rename File…", "", cx, Self::ask_to_rename_file)
					.disabled(selected != 1),
				Self::item("Move to Trash…", "", cx, Self::ask_to_trash).disabled(none),
			],
		];
		self.show_menu(groups, position, window, cx);
	}

	fn open_tab_menu(&mut self, tab: usize, window: &mut Window, cx: &mut Context<Self>) {
		self.focus_list(window, cx);
		// Otherwise the panel would take the keyboard from the menu.
		cx.stop_propagation();
		let groups = vec![
			vec![
				Self::item("New Playlist…", "ctrl-t", cx, Self::ask_for_new_tab),
				Self::item("Rename…", "f2", cx, move |this, window, cx| {
					this.ask_to_rename_tab(tab, window, cx);
				})
				.disabled(tab == 0),
				Self::item("Make a Copy", "", cx, move |this, _, cx| {
					this.state.update(cx, |state, cx| {
						state.library.copy(tab);
						state.playlists_changed(cx);
					});
				}),
			],
			vec![
				Self::item("Remove…", "ctrl-w", cx, move |this, window, cx| {
					this.ask_to_remove_tab(tab, window, cx);
				})
				.disabled(tab == 0),
			],
		];
		self.show_menu(groups, window.mouse_position(), window, cx);
	}

	fn open_sort_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let (sort, groups) = self.state.read(cx).order();
		// The one rule in use, if it is a simple one.
		let rule = match sort.as_slice() {
			[rule] => Some(rule.clone()),
			_ => None,
		};
		let descending = rule.as_ref().is_some_and(|rule| rule.starts_with('-'));
		let by_folder = groups == ["folder"];
		let order = |label: &'static str, sort: Vec<String>, groups: Vec<String>| {
			Self::item(label, "", cx, move |this, _, cx| {
				this.state
					.update(cx, |state, cx| state.set_order(&sort, &groups, cx));
			})
		};
		let mut fields =
			vec![order("Your Own Order", Vec::new(), groups.clone()).checked(sort.is_empty())];
		fields.extend(SORT_FIELDS.iter().map(|field| {
			let is_used = rule
				.as_ref()
				.is_some_and(|rule| rule.trim_start_matches('-') == *field);
			// It keeps the present direction.
			let new = if descending {
				format!("-{field}")
			} else {
				(*field).to_owned()
			};
			order(sort_dialog::label(field), vec![new], groups.clone()).checked(is_used)
		}));
		let turned = rule
			.iter()
			.map(|rule| sort_dialog::reversed(rule))
			.collect();
		let folder = if by_folder {
			Vec::new()
		} else {
			vec!["folder".to_owned()]
		};
		let is_sorted = !sort.is_empty() || !groups.is_empty();
		let entries = vec![
			fields,
			vec![
				order("Descending", turned, groups.clone())
					.checked(descending)
					.disabled(rule.is_none()),
				order("Group by Folder", sort.clone(), folder).checked(by_folder),
				Self::item("More Sorting and Groups…", "", cx, |this, window, cx| {
					sort_dialog::open(&this.state, window, cx);
				}),
			],
			// Afterwards the files can be moved by hand.
			vec![
				Self::item("Make This Your Own Order", "", cx, |this, _, cx| {
					this.edit(Playlist::keep_order, cx);
				})
				.disabled(!is_sorted),
			],
		];
		let position = self.below_tabs(window);
		self.show_menu(entries, position, window, cx);
	}

	fn open_panel_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
		let state = self.state.read(cx);
		let action = |name| action_item(state, &self.workspace, name);
		let is_empty = state.playlist().items.is_empty();
		let plays = state.library.lists[state.library.active]
			.playing_item()
			.is_some();
		let groups = vec![
			vec![action("addFiles"), action("addFolder")],
			vec![
				Self::item("New Playlist…", "ctrl-t", cx, Self::ask_for_new_tab),
				Self::item("Search…", "ctrl-f", cx, Self::open_search),
				action("savePlaylist").disabled(is_empty),
				Self::item("Scroll to Playing File", "", cx, |this, _, cx| {
					this.show_playing(cx);
				})
				.disabled(!plays),
			],
			vec![Self::item("Clear…", "", cx, Self::ask_to_clear).disabled(is_empty)],
		];
		let position = self.below_tabs(window);
		self.show_menu(groups, position, window, cx);
	}

	/// The place for the menu of a button that was just clicked.
	fn below_tabs(&self, window: &Window) -> Point<Pixels> {
		let top = self.bounds.get().top() + px(TABS_HEIGHT);
		point(window.mouse_position().x - px(12.0), top)
	}

	// Drawing

	fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		let theme = cx.theme().clone();
		let state = self.state.read(cx);
		let library = &state.library;
		let mark = if state.player.playing() {
			IconName::Play
		} else {
			IconName::Pause
		};
		let tabs: Vec<Tab> = library
			.lists
			.iter()
			.enumerate()
			.map(|(index, list)| {
				let name = div().min_w_0().truncate().child(list.name.clone());
				let mut tab = Tab::new().label_element(name);
				if index == library.active && state.player.has_file() {
					tab = tab.prefix(Icon::new(mark).size(px(12.0)).text_color(theme.primary));
				}
				if index > 0 && index == library.visible {
					let remove = Button::new("remove-tab")
						.icon(IconName::Close)
						.ghost()
						.xsmall()
						.tooltip("Remove Playlist (Ctrl+W)")
						.on_click(cx.listener(move |this, _, window, cx| {
							this.ask_to_remove_tab(index, window, cx);
						}));
					tab = tab.suffix(remove);
				}
				tab
			})
			.collect();
		let (sort, groups) = state.order();
		let is_sorted = !sort.is_empty() || !groups.is_empty();
		let sort_icon = if sort.first().is_some_and(|rule| rule.starts_with('-')) {
			IconName::SortDescending
		} else {
			IconName::SortAscending
		};
		// A tooltip would cover the menu that its button opens.
		let menu_is_open = self
			.workspace
			.upgrade()
			.is_some_and(|workspace| workspace.read(cx).has_menu());
		let button = |id: &'static str, icon, tip: &'static str| {
			let button = Button::new(id).icon(icon).ghost().small();
			if menu_is_open {
				button
			} else {
				button.tooltip(tip)
			}
		};
		let buttons = h_flex()
			.flex_none()
			.px_1()
			.child(
				button("new-tab", IconName::Plus, "New Playlist (Ctrl+T)").on_click(cx.listener(
					|this, _, window, cx| {
						this.ask_for_new_tab(window, cx);
					},
				)),
			)
			.child(
				button("sort", sort_icon, "Sort and Group")
					.label_color(is_sorted.then_some(theme.primary))
					.on_click(cx.listener(|this, _, window, cx| {
						this.open_sort_menu(window, cx);
					})),
			)
			.child(
				button("panel-menu", IconName::Ellipsis, "Playlist Menu").on_click(cx.listener(
					|this, _, window, cx| {
						this.open_panel_menu(window, cx);
					},
				)),
			);
		TabBar::new("playlist-tabs")
			.selected_index(library.visible)
			.children(tabs)
			.on_click(cx.listener(|this, tab: &usize, window, cx| {
				this.focus_list(window, cx);
				this.state.update(cx, |state, cx| state.show_tab(*tab, cx));
			}))
			.on_double_click(cx.listener(|this, tab: &usize, window, cx| {
				this.ask_to_rename_tab(*tab, window, cx);
			}))
			.on_middle_click(cx.listener(|this, tab: &usize, window, cx| {
				this.ask_to_remove_tab(*tab, window, cx);
			}))
			.on_right_click(cx.listener(|this, tab: &usize, window, cx| {
				this.open_tab_menu(*tab, window, cx);
			}))
			.on_reorder(cx.listener(|this, tab: &crate::ui::TabMove, _, cx| {
				this.state.update(cx, |state, cx| {
					state.library.move_list(tab.from, tab.to);
					state.playlists_changed(cx);
				});
			}))
			.suffix(buttons)
	}

	fn render_search(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		h_flex()
			.flex_none()
			.h(px(38.0))
			.pl_2()
			.pr_1()
			.gap_1()
			.on_action(cx.listener(|this, _: &MoveDown, window, cx| {
				this.finish_search(window, cx);
			}))
			.child(
				div()
					.flex_1()
					.min_w_0()
					.child(Input::new(&self.search).small()),
			)
			.child(
				Button::new("close-search")
					.icon(IconName::Close)
					.ghost()
					.small()
					.tooltip("Close Search (Esc)")
					.on_click(cx.listener(|this, _, window, cx| this.close_search(window, cx))),
			)
	}

	fn render_line(
		&self,
		line: &Line,
		has_focus: bool,
		cx: &mut Context<Self>,
	) -> impl IntoElement + use<> {
		let theme = cx.theme().clone();
		let (row, index) = match line {
			Line::Heading(text) => {
				return h_flex()
					.id("heading")
					.h(px(ROW_HEIGHT))
					.w_full()
					.px_3()
					.bg(theme.foreground.opacity(0.06))
					.text_xs()
					.font_weight(FontWeight::SEMIBOLD)
					.text_color(theme.muted_foreground)
					.child(
						div()
							.min_w_0()
							.overflow_hidden()
							.whitespace_nowrap()
							// The end of a folder's path says the most.
							.text_ellipsis_start()
							.child(text.clone()),
					);
			}
			Line::File { row, index } => (*row, *index),
		};
		let state = self.state.read(cx);
		let list = state.playlist();
		// The list may have changed since the lines were counted.
		let Some(item) = list.items.get(index) else {
			return h_flex().id("gone");
		};
		let is_current = list.playing_item().is_some_and(|other| other.id == item.id);
		let player = &state.player;
		let is_open =
			is_current && player.has_file() && state.library.visible == state.library.active;
		let has_cursor = has_focus && list.cursor_item().is_some_and(|other| other.id == item.id);
		let played = (is_open && player.duration > 0.0)
			.then(|| (player.position / player.duration).clamp(0.0, 1.0) as f32);
		let mark = if player.playing() {
			IconName::Play
		} else {
			IconName::Pause
		};
		let duration = item.entry.duration;
		let length = (duration > 0.0).then(|| format::time(duration));
		let (color, quiet) = if is_current {
			(theme.primary, theme.primary)
		} else {
			(theme.foreground, theme.muted_foreground)
		};
		let press = cx.listener(move |this, event: &MouseDownEvent, window, cx| {
			this.press_row(row, event, window, cx);
		});
		let press_right = cx.listener(move |this, event: &MouseDownEvent, window, cx| {
			this.press_row(row, event, window, cx);
		});

		h_flex()
			.id(("file", row))
			.relative()
			.h(px(ROW_HEIGHT))
			.w_full()
			.px_3()
			.gap_2()
			.text_sm()
			.text_color(color)
			.map(|line| {
				if item.selected {
					line.bg(theme.list_active)
				} else {
					line.when(row % 2 == 1, |line| line.bg(theme.foreground.opacity(0.03)))
						.hover(|line| line.bg(theme.list_hover))
				}
			})
			.on_mouse_down(MouseButton::Left, press)
			.on_mouse_down(MouseButton::Right, press_right)
			// How much of the file has played.
			.children(played.map(|share| {
				div()
					.absolute()
					.left_0()
					.top_0()
					.h_full()
					.w(relative(share))
					.bg(theme.primary.opacity(0.18))
			}))
			// The row that the keyboard is on.
			.when(has_cursor, |line| {
				line.child(
					div()
						.absolute()
						.inset_0()
						.border_1()
						.border_color(theme.muted_foreground),
				)
			})
			.when(is_open, |line| {
				line.child(Icon::new(mark).size(px(12.0)).text_color(theme.primary))
			})
			.child(
				div()
					.flex_1()
					.min_w_0()
					.truncate()
					.when(is_open, |title| title.font_weight(FontWeight::MEDIUM))
					.child(media::shown_title(&item.entry)),
			)
			.children(length.map(|length| {
				div()
					.flex_none()
					.text_xs()
					.font_family(theme.mono_font_family.clone())
					.text_color(quiet)
					.child(length)
			}))
	}

	fn render_list(&mut self, has_focus: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
		let theme = cx.theme().clone();
		let list = self.state.read(cx).playlist();
		let lines = Rc::new(lines(list));
		if let Some((id, strategy)) = self.reveal.take() {
			let place = lines.iter().position(
				|line| matches!(line, Line::File { index, .. } if list.items[*index].id == id),
			);
			if let Some(place) = place {
				self.scroll.scroll_to_item(place, strategy);
			}
		}
		let hint = if list.search().is_empty() {
			"Drop videos or folders here"
		} else {
			"Nothing found"
		};
		// Where dragged files will land.
		let landing = self
			.dragged()
			.filter(|_| !lines.is_empty() && list.can_move())
			.map(|y| {
				let offset = f32::from(self.scroll.0.borrow().base_handle.offset().y);
				let lowest = f32::from(self.view().size.height) - 2.0;
				let place = self.gap_under(y, cx) as f32 * ROW_HEIGHT + offset - 1.0;
				div()
					.absolute()
					.left_0()
					.w_full()
					.top(px(place.min(lowest).max(0.0)))
					.h(px(2.0))
					.bg(theme.primary)
			});
		let count = lines.len();
		let empty = cx.listener(Self::press_empty);
		let empty_right = cx.listener(Self::press_empty);

		div()
			.id("files")
			.relative()
			.flex_1()
			.min_h_0()
			.on_mouse_down(MouseButton::Left, empty)
			.on_mouse_down(MouseButton::Right, empty_right)
			.map(|area| {
				if count == 0 {
					return area.child(
						h_flex()
							.size_full()
							.px_4()
							.justify_center()
							.text_sm()
							.text_center()
							.text_color(theme.muted_foreground)
							.child(hint),
					);
				}
				area.child(
					uniform_list(
						"playlist-rows",
						count,
						cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
							lines[range]
								.iter()
								.map(|line| this.render_line(line, has_focus, cx))
								.collect::<Vec<_>>()
						}),
					)
					.track_scroll(&self.scroll)
					.size_full(),
				)
				.child(Scrollbar::new(
					"playlist-scrollbar",
					&self.scroll,
					&self.scrollbar_dragging,
				))
			})
			.children(landing)
	}
}

impl Render for PlaylistPanel {
	fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
		if !cx.has_active_drag() {
			self.drop = None;
		}
		if self.edge_scroll() {
			window.request_animation_frame();
		}
		let theme = cx.theme().clone();
		let has_focus = self.list_has_focus(window);
		let (view, bounds) = (cx.entity(), self.bounds.clone());
		// Follows the mouse everywhere in the window, so a drag goes on outside the list.
		let follower = canvas(
			|_, _, _| {},
			move |area, (), window, _| {
				bounds.set(area);
				follow_mouse(&view, window);
			},
		)
		.absolute()
		.size_full();

		v_flex()
			.id("playlist-panel")
			.key_context("Playlist")
			.track_focus(&self.focus)
			.relative()
			.size_full()
			.bg(theme.background)
			.on_key_down(cx.listener(Self::key_down))
			.child(follower)
			.child(self.render_tabs(cx))
			.when(self.searching, |panel| panel.child(self.render_search(cx)))
			.child(self.render_list(has_focus, cx))
	}
}

/// GPUI forgets these with each frame, so they are added every time.
fn follow_mouse(view: &Entity<PlaylistPanel>, window: &mut Window) {
	let moving = view.clone();
	window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
		if phase == DispatchPhase::Bubble {
			moving.update(cx, |panel, cx| panel.mouse_moved(event, cx));
		}
	});
	let releasing = view.clone();
	window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
		if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
			releasing.update(cx, PlaylistPanel::mouse_released);
		}
	});
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::library::read_rules;
	use crate::media::Entry;

	#[test]
	fn headings_stand_above_their_files() {
		let paths = ["/b/1.mkv", "/a/2.mkv", "/b/3.mkv"];
		let entries = paths.map(|path| Entry::new(path.to_owned())).to_vec();
		let mut list = Playlist::new("Films".to_owned(), entries);
		assert_eq!(lines(&list).len(), 3, "no groups, no headings");
		list.set_order(Vec::new(), read_rules(&["folder".to_owned()]));
		let shown: Vec<_> = lines(&list)
			.iter()
			.map(|line| match line {
				Line::Heading(text) => text.to_string(),
				Line::File { row, index } => format!("{row} {}", list.items[*index].entry.path),
			})
			.collect();
		assert_eq!(
			shown,
			["/a", "0 /a/2.mkv", "/b", "1 /b/1.mkv", "2 /b/3.mkv"]
		);
	}

	#[test]
	fn files_land_in_the_closest_gap() {
		assert_eq!(gap_at(-50.0, 3), 0);
		assert_eq!(gap_at(13.0, 3), 0);
		assert_eq!(gap_at(15.0, 3), 1);
		assert_eq!(gap_at(500.0, 3), 3);
	}

	#[test]
	fn the_sort_menu_only_has_known_fields() {
		for field in SORT_FIELDS {
			assert_ne!(sort_dialog::label(field), "", "{field}");
		}
	}
}
