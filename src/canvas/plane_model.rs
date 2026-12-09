use super::*;

pub(super) struct Pan {
    pub(super) owner: EntityId,
}

/// The canvas's box, and the pointer and viewport at the press of a pan under way.
#[derive(Default)]
pub(super) struct Plane {
    pub(super) bounds: Bounds<Pixels>,
    pub(super) grip: Option<(Point<Pixels>, Viewport)>,
    pub(super) touch: Option<(Point<Pixels>, Viewport)>,
}

/// Endless plane; drag/wheel pans, modifier-wheel or GPUI pinch zooms. Do not combine pinch paths.
#[derive(IntoElement)]
pub struct InfiniteCanvas {
    pub(super) id: ElementId,
    pub(super) viewport: Viewport,
    pub(super) shapes: Vec<Shape>,
    pub(super) links: Vec<Link>,
    pub(super) artboards: Vec<Artboard>,
    pub(super) guides: Vec<Guide>,
    pub(super) rulers: bool,
    pub(super) layers: Vec<AnyElement>,
    pub(super) touch_pannable: bool,
    pub(super) on_viewport: Option<OnViewport>,
}

impl InfiniteCanvas {
    pub fn new(id: impl Into<ElementId>, viewport: Viewport) -> Self {
        Self {
            id: id.into(),
            viewport,
            shapes: Vec::new(),
            links: Vec::new(),
            artboards: Vec::new(),
            guides: Vec::new(),
            rulers: false,
            layers: Vec::new(),
            touch_pannable: true,
            on_viewport: None,
        }
    }

    pub fn shapes(mut self, shapes: impl IntoIterator<Item = Shape>) -> Self {
        self.shapes = shapes.into_iter().collect();
        self
    }

    /// Lines between shapes that follow them, drawn over the shapes; each names two shapes on the canvas.
    pub fn links(mut self, links: impl IntoIterator<Item = Link>) -> Self {
        self.links = links.into_iter().collect();
        self
    }

    pub fn artboards(mut self, artboards: impl IntoIterator<Item = Artboard>) -> Self {
        self.artboards = artboards.into_iter().collect();
        self
    }

    pub fn guides(mut self, guides: impl IntoIterator<Item = Guide>) -> Self {
        self.guides = guides.into_iter().collect();
        self
    }

    /// Rulers along the top and the left, in canvas units.
    pub fn rulers(mut self) -> Self {
        self.rulers = true;
        self
    }

    /// Lays an element over the plane, in its view's pixels, as a selection or handles are.
    pub fn layer(mut self, element: impl IntoElement) -> Self {
        self.layers.push(element.into_any_element());
        self
    }

    /// Lets an overlaid tool layer claim one-finger drags while keeping pinch zoom available.
    pub fn touch_pannable(mut self, touch_pannable: bool) -> Self {
        self.touch_pannable = touch_pannable;
        self
    }

    /// Gets the viewport after each pan and zoom.
    pub fn on_viewport(
        mut self,
        handler: impl Fn(Viewport, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_viewport = Some(Rc::new(handler));
        self
    }
}
