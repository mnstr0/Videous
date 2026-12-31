// SPDX-License-Identifier: GPL-3.0-or-later

//! What we ask of a Wayland desktop: a surface for the video below the window, and showing it in
//! HDR.
//!
//! The window is see-through where the video is. (VLC layers its window the same way, see its
//! modules/gui/qt/maininterface/compositor_wayland_module.c.)

use std::ffi::c_void;
use std::os::fd::AsFd;
use std::sync::Arc;

use wayland_client::backend::{Backend, ObjectId};
use wayland_client::globals::{GlobalListContents, registry_queue_init};
use wayland_client::protocol::{
	wl_buffer::WlBuffer, wl_compositor::WlCompositor, wl_region::WlRegion, wl_registry::WlRegistry,
	wl_subcompositor::WlSubcompositor, wl_subsurface::WlSubsurface, wl_surface::WlSurface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::color_management::v1::client::{
	wp_color_management_surface_feedback_v1::{self, WpColorManagementSurfaceFeedbackV1},
	wp_color_management_surface_v1::WpColorManagementSurfaceV1,
	wp_color_manager_v1::{
		self, Feature, Primaries, RenderIntent, TransferFunction, WpColorManagerV1,
	},
	wp_image_description_creator_params_v1::WpImageDescriptionCreatorParamsV1,
	wp_image_description_info_v1::{self, WpImageDescriptionInfoV1},
	wp_image_description_v1::{self, WpImageDescriptionV1},
};
use wayland_protocols::wp::content_type::v1::client::{
	wp_content_type_manager_v1::WpContentTypeManagerV1,
	wp_content_type_v1::{Type as ContentType, WpContentTypeV1},
};
use wayland_protocols::wp::presentation_time::client::{
	wp_presentation::WpPresentation,
	wp_presentation_feedback::{self, WpPresentationFeedback},
};
use wayland_protocols::wp::single_pixel_buffer::v1::client::wp_single_pixel_buffer_manager_v1::WpSinglePixelBufferManagerV1;
use wayland_protocols::wp::viewporter::client::{
	wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};

/// The brightness of white in normal windows, on the scale of HDR video (ITU-R BT.2408). mpv
/// and the Wayland protocol use the same number.
const REFERENCE_WHITE: f64 = 203.0;
/// The brightest that HDR video can ask for.
pub const PQ_MAXIMUM: u32 = 10_000;

/// Where the video is, in the desktop's units, from the window's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
	pub x: i32,
	pub y: i32,
	pub width: i32,
	pub height: i32,
}

/// The window's end: decides where the video is. Moving it takes effect together with the
/// window's next frame, so both stay together.
pub struct Layer {
	connection: Connection,
	video: WlSubsurface,
	backdrop: Option<Backdrop>,
	place: Option<Place>,
}

/// Plain black behind the video. While the window changes its size, the video follows a moment
/// later; without this, the desktop would shine through the gap.
struct Backdrop {
	surface: WlSurface,
	subsurface: WlSubsurface,
	viewport: WpViewport,
	buffer: WlBuffer,
}

/// The video thread's end.
pub struct Screen {
	pub connection: Connection,
	pub queue: EventQueue<Colors>,
	surface: WlSurface,
	compositor: WlCompositor,
	viewport: WpViewport,
	/// How the desktop should understand the video's colors, if it knows more than one way.
	surface_colors: Option<WpColorManagementSurfaceV1>,
	pub colors: Colors,
	/// Tells when a picture has reached the screen, if the desktop can.
	presentation: Option<WpPresentation>,
	/// How many pictures were followed to the screen.
	followed: u64,
	shown_size: (i32, i32),
	shown_format: Option<Arc<HdrFormat>>,
}

/// Puts a surface for the video below a window.
///
/// # Safety
/// Both must be valid Wayland pointers (a `wl_display` and a `wl_surface`), and the display must
/// stay open while the results are in use.
pub unsafe fn attach(display: *mut c_void, window: *mut c_void) -> Result<(Layer, Screen), String> {
	let error = |error: &dyn std::fmt::Display| format!("The desktop can't show video: {error}");
	// SAFETY: promised by the caller.
	let backend = unsafe { Backend::from_foreign_display(display.cast()) };
	let connection = Connection::from_backend(backend);
	// Events for our objects go into a queue of their own, apart from the window's.
	let (globals, queue) = registry_queue_init::<Colors>(&connection).map_err(|e| error(&e))?;
	let handle = queue.handle();

	// SAFETY: the caller promises that this is a surface.
	let window = unsafe { ObjectId::from_ptr(WlSurface::interface(), window.cast()) }
		.map_err(|e| error(&e))?;
	let window = WlSurface::from_id(&connection, window).map_err(|e| error(&e))?;

	let compositor: WlCompositor = globals.bind(&handle, 1..=4, ()).map_err(|e| error(&e))?;
	let subcompositor: WlSubcompositor = globals.bind(&handle, 1..=1, ()).map_err(|e| error(&e))?;
	let viewporter: WpViewporter = globals.bind(&handle, 1..=1, ()).map_err(|e| error(&e))?;
	let pixels: Option<WpSinglePixelBufferManagerV1> = globals.bind(&handle, 1..=1, ()).ok();
	let manager: Option<WpColorManagerV1> = globals.bind(&handle, 1..=1, ()).ok();

	let kinds: Option<WpContentTypeManagerV1> = globals.bind(&handle, 1..=1, ()).ok();
	let presentation: Option<WpPresentation> = globals.bind(&handle, 1..=1, ()).ok();

	let below = |surface: &WlSurface, above: &WlSurface| {
		let subsurface = subcompositor.get_subsurface(surface, &window, &handle, ());
		subsurface.place_below(above);
		// The mouse belongs to the window.
		let nothing = compositor.create_region(&handle, ());
		surface.set_input_region(Some(&nothing));
		nothing.destroy();
		subsurface
	};
	let surface = compositor.create_surface(&handle, ());
	let video = below(&surface, &window);
	// New pictures appear when they are ready, without waiting for the window to draw.
	video.set_desync();
	// Lets the desktop and the screen choose what suits video. It counts from the first picture on.
	if let Some(kinds) = kinds {
		kinds
			.get_surface_content_type(&surface, &handle, ())
			.set_content_type(ContentType::Video);
		kinds.destroy();
	}
	let backdrop = pixels.map(|pixels| {
		let behind = compositor.create_surface(&handle, ());
		Backdrop {
			subsurface: below(&behind, &surface),
			viewport: viewporter.get_viewport(&behind, &handle, ()),
			buffer: pixels.create_u32_rgba_buffer(0, 0, 0, u32::MAX, &handle, ()),
			surface: behind,
		}
	});

	let feedback = manager
		.as_ref()
		.map(|manager| manager.get_surface_feedback(&window, &handle, ()));
	let screen = Screen {
		viewport: viewporter.get_viewport(&surface, &handle, ()),
		surface_colors: manager
			.as_ref()
			.map(|manager| manager.get_surface(&surface, &handle, ())),
		colors: Colors {
			manager,
			feedback,
			..Colors::default()
		},
		connection: connection.clone(),
		queue,
		surface,
		compositor,
		presentation,
		followed: 0,
		shown_size: (0, 0),
		shown_format: None,
	};
	let layer = Layer {
		connection,
		video,
		backdrop,
		place: None,
	};
	Ok((layer, screen))
}

impl Layer {
	/// Moves the video. Returns whether that is a change.
	pub fn set_place(&mut self, place: Place) -> bool {
		if self.place == Some(place) || place.width < 1 || place.height < 1 {
			return false;
		}
		self.place = Some(place);
		self.video.set_position(place.x, place.y);
		if let Some(backdrop) = &self.backdrop {
			backdrop.subsurface.set_position(place.x, place.y);
			backdrop.viewport.set_destination(place.width, place.height);
			backdrop.surface.attach(Some(&backdrop.buffer), 0, 0);
			backdrop.surface.damage(0, 0, i32::MAX, i32::MAX);
			backdrop.surface.commit();
		}
		let _ = self.connection.flush();
		true
	}
}

impl Screen {
	/// Reads what the desktop has sent so far.
	pub fn dispatch(&mut self) -> Result<(), String> {
		self.queue
			.dispatch_pending(&mut self.colors)
			.map(|_| ())
			.map_err(|error| error.to_string())
	}

	/// The first questions about colors, once the desktop has described what it can do.
	pub fn ask_about_colors(&mut self) -> Result<(), String> {
		self.queue
			.roundtrip(&mut self.colors)
			.map_err(|error| error.to_string())?;
		let handle = self.queue.handle();
		self.colors.measure(&handle);
		Ok(())
	}

	pub fn new_format(&self, peak: u32) -> Option<Arc<HdrFormat>> {
		self.colors.new_format(peak, &self.queue.handle())
	}

	/// Describes the picture that is about to be shown.
	pub fn describe(&mut self, size: (i32, i32), format: Option<&Arc<HdrFormat>>) {
		if self.shown_size != size {
			self.shown_size = size;
			self.viewport.set_destination(size.0, size.1);
			let region = self.compositor.create_region(&self.queue.handle(), ());
			region.add(0, 0, size.0, size.1);
			self.surface.set_opaque_region(Some(&region));
			region.destroy();
		}
		if self.shown_format.as_ref() != format {
			if let Some(colors) = &self.surface_colors {
				match format {
					Some(format) => {
						colors.set_image_description(&format.description, RenderIntent::Perceptual)
					}
					None => colors.unset_image_description(),
				}
			}
			self.shown_format = format.cloned();
		}
	}

	/// Asks when the picture that is about to be shown reaches the screen. Gives its number, which
	/// `Colors::seen` reaches at that moment, or `None` if the desktop can't tell.
	pub fn follow_picture(&mut self) -> Option<u64> {
		let presentation = self.presentation.as_ref()?;
		self.followed += 1;
		presentation.feedback(&self.surface, &self.queue.handle(), self.followed);
		Some(self.followed)
	}

	/// The video's surface, for OpenGL.
	pub fn surface_pointer(&self) -> *mut c_void {
		self.surface.id().as_ptr().cast()
	}

	/// The connection's file, readable when the desktop has sent something.
	pub fn socket(&self) -> std::os::fd::BorrowedFd<'_> {
		self.connection.as_fd()
	}
}

/// Tells the desktop what the numbers in our picture mean: BT.2020 colors with the PQ curve, as
/// in HDR10, and no brighter than `peak`.
#[derive(Debug, PartialEq)]
pub struct HdrFormat {
	pub peak: u32,
	description: WpImageDescriptionV1,
}

impl HdrFormat {
	pub fn id(&self) -> ObjectId {
		self.description.id()
	}
}

impl Drop for HdrFormat {
	fn drop(&mut self) {
		self.description.destroy();
	}
}

/// What an image description is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Purpose {
	/// Describes our picture.
	Picture,
	/// Describes the screen the window is on.
	Screen,
}

/// What the desktop says about colors, and about the pictures it has shown.
#[derive(Default)]
pub struct Colors {
	manager: Option<WpColorManagerV1>,
	feedback: Option<WpColorManagementSurfaceFeedbackV1>,
	/// Whether the desktop understands our kind of HDR picture (see `HdrFormat`).
	parametric: bool,
	pq: bool,
	bt2020: bool,
	mastering: bool,
	/// The question about the screen that is still open, and the answer so far.
	question: Option<WpImageDescriptionV1>,
	white: u32,
	brightest: u32,
	/// The brightest light the screen can show, in nits as HDR video counts them: 203 is the
	/// white of normal windows. 0 when the screen has nothing brighter than that, so when it is
	/// not in HDR mode.
	pub screen_peak: u32,
	/// Formats that the desktop has accepted or refused since the last look.
	pub answers: Vec<(ObjectId, bool)>,
	/// The number of the latest picture that is on the screen, or was replaced before it got
	/// there. See `Screen::follow_picture`.
	pub seen: u64,
}

/// The brightest light of a screen, from what the desktop says about it. See `screen_peak`.
fn peak_of(white: u32, brightest: u32) -> u32 {
	if white == 0 || brightest <= white {
		return 0;
	}
	let peak = REFERENCE_WHITE * f64::from(brightest) / f64::from(white);
	// Both numbers are positive, and `as` stops at the largest number.
	(peak.round() as u32).min(PQ_MAXIMUM)
}

impl Colors {
	fn knows_hdr(&self) -> bool {
		self.manager.is_some() && self.parametric && self.pq && self.bt2020
	}

	/// Asks how bright the screen under the window can get.
	fn measure(&mut self, handle: &QueueHandle<Self>) {
		if let Some(old) = self.question.take() {
			old.destroy();
		}
		if !self.knows_hdr() {
			return;
		}
		// Lets tests on a screen without HDR go through all steps anyway.
		if cfg!(debug_assertions)
			&& let Some(peak) = std::env::var("VIDEOUS_SCREEN_PEAK")
				.ok()
				.and_then(|peak| peak.parse().ok())
		{
			self.screen_peak = peak;
			return;
		}
		(self.white, self.brightest) = (0, 0);
		self.question = self
			.feedback
			.as_ref()
			.map(|feedback| feedback.get_preferred_parametric(handle, Purpose::Screen));
	}

	/// Prepares a format. The desktop then says whether it can use it, see `answers`.
	fn new_format(&self, peak: u32, handle: &QueueHandle<Self>) -> Option<Arc<HdrFormat>> {
		let manager = self.manager.as_ref().filter(|_| self.knows_hdr())?;
		let creator = manager.create_parametric_creator(handle, ());
		creator.set_tf_named(TransferFunction::St2084Pq);
		creator.set_primaries_named(Primaries::Bt2020);
		if self.mastering {
			// Without this the desktop would expect up to 10000 nits, and darken the picture to
			// make room for them.
			creator.set_mastering_luminance(0, peak);
		}
		Some(Arc::new(HdrFormat {
			peak,
			description: creator.create(handle, Purpose::Picture),
		}))
	}
}

impl Dispatch<WpColorManagerV1, ()> for Colors {
	fn event(
		state: &mut Self,
		_: &WpColorManagerV1,
		event: wp_color_manager_v1::Event,
		(): &(),
		_: &Connection,
		_: &QueueHandle<Self>,
	) {
		use wp_color_manager_v1::Event;
		match event {
			Event::SupportedFeature {
				feature: WEnum::Value(feature),
			} => {
				state.parametric |= feature == Feature::Parametric;
				state.mastering |= feature == Feature::SetMasteringDisplayPrimaries;
			}
			Event::SupportedTfNamed {
				tf: WEnum::Value(curve),
			} => state.pq |= curve == TransferFunction::St2084Pq,
			Event::SupportedPrimariesNamed {
				primaries: WEnum::Value(primaries),
			} => state.bt2020 |= primaries == Primaries::Bt2020,
			_ => {}
		}
	}
}

impl Dispatch<WpColorManagementSurfaceFeedbackV1, ()> for Colors {
	fn event(
		state: &mut Self,
		_: &WpColorManagementSurfaceFeedbackV1,
		_: wp_color_management_surface_feedback_v1::Event,
		(): &(),
		_: &Connection,
		handle: &QueueHandle<Self>,
	) {
		// The window is on another screen, or the screen was changed.
		state.measure(handle);
	}
}

impl Dispatch<WpImageDescriptionV1, Purpose> for Colors {
	fn event(
		state: &mut Self,
		description: &WpImageDescriptionV1,
		event: wp_image_description_v1::Event,
		purpose: &Purpose,
		_: &Connection,
		handle: &QueueHandle<Self>,
	) {
		let accepted = match event {
			wp_image_description_v1::Event::Ready { .. } => true,
			wp_image_description_v1::Event::Failed { .. } => false,
			_ => return,
		};
		match purpose {
			Purpose::Picture => state.answers.push((description.id(), accepted)),
			Purpose::Screen if accepted => {
				description.get_information(handle, description.id());
			}
			Purpose::Screen => {}
		}
	}
}

/// The answer to a question about the screen. It remembers which one it belongs to.
impl Dispatch<WpImageDescriptionInfoV1, ObjectId> for Colors {
	fn event(
		state: &mut Self,
		_: &WpImageDescriptionInfoV1,
		event: wp_image_description_info_v1::Event,
		question: &ObjectId,
		_: &Connection,
		_: &QueueHandle<Self>,
	) {
		use wp_image_description_info_v1::Event;
		if state.question.as_ref().map(Proxy::id).as_ref() != Some(question) {
			return;
		}
		match event {
			Event::Luminances { reference_lum, .. } => state.white = reference_lum,
			Event::TargetLuminance { max_lum, .. } => state.brightest = max_lum,
			Event::Done => {
				state.screen_peak = peak_of(state.white, state.brightest);
				if let Some(question) = state.question.take() {
					question.destroy();
				}
			}
			_ => {}
		}
	}
}

/// What became of a picture. It remembers the picture's number.
impl Dispatch<WpPresentationFeedback, u64> for Colors {
	fn event(
		state: &mut Self,
		_: &WpPresentationFeedback,
		event: wp_presentation_feedback::Event,
		picture: &u64,
		_: &Connection,
		_: &QueueHandle<Self>,
	) {
		use wp_presentation_feedback::Event;
		if matches!(event, Event::Presented { .. } | Event::Discarded) {
			state.seen = state.seen.max(*picture);
		}
	}
}

impl Dispatch<WlRegistry, GlobalListContents> for Colors {
	fn event(
		_: &mut Self,
		_: &WlRegistry,
		_: <WlRegistry as Proxy>::Event,
		_: &GlobalListContents,
		_: &Connection,
		_: &QueueHandle<Self>,
	) {
	}
}

delegate_noop!(Colors: ignore WlCompositor);
delegate_noop!(Colors: ignore WlSubcompositor);
delegate_noop!(Colors: ignore WlSubsurface);
delegate_noop!(Colors: ignore WlSurface);
delegate_noop!(Colors: ignore WlRegion);
delegate_noop!(Colors: ignore WlBuffer);
delegate_noop!(Colors: ignore WpViewporter);
delegate_noop!(Colors: ignore WpViewport);
delegate_noop!(Colors: ignore WpSinglePixelBufferManagerV1);
delegate_noop!(Colors: ignore WpContentTypeManagerV1);
delegate_noop!(Colors: ignore WpContentTypeV1);
delegate_noop!(Colors: ignore WpPresentation);
delegate_noop!(Colors: ignore WpColorManagementSurfaceV1);
delegate_noop!(Colors: ignore WpImageDescriptionCreatorParamsV1);

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn screens_without_hdr_have_no_peak() {
		assert_eq!(peak_of(0, 0), 0);
		assert_eq!(peak_of(80, 80), 0);
		assert_eq!(peak_of(203, 100), 0);
	}

	#[test]
	fn the_peak_is_measured_against_white() {
		assert_eq!(peak_of(203, 1000), 1000);
		// White is brighter here, so there is less room above it.
		assert_eq!(peak_of(406, 1000), 500);
		assert_eq!(peak_of(1, 10_000), PQ_MAXIMUM);
	}
}
