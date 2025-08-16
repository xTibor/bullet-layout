use std::collections::VecDeque;
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;

use rand::Rng;
use rand::seq::IteratorRandom;

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

type Pixels = isize;
type Frames = isize;
type Priority = usize;

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

#[non_exhaustive]
#[derive(Debug)]
pub enum LayoutError {
    InvalidContainerSize { width: Pixels, height: Pixels },
    InvalidContainerPriorityClassCount { priority_class_count: usize },
    NoContainerWidth,
    NoContainerHeight,
    InvalidRequestSize { width: Pixels, height: Pixels },
    InvalidRequestPriority { priority: Priority },
    InvalidRequestDuration { frame_duration: Frames },
    NoRequestWidth,
    NoRequestHeight,
    NoRequestDuration,
    NoRequestContents,
}

impl fmt::Display for LayoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LayoutError::InvalidContainerSize { width, height } => {
                write!(f, "Invalid container size ({width:}x{height:})")
            }
            LayoutError::InvalidContainerPriorityClassCount { priority_class_count } => {
                write!(f, "Invalid container priority class count ({priority_class_count:})")
            }
            LayoutError::NoContainerWidth => {
                write!(f, "No container width specified")
            }
            LayoutError::NoContainerHeight => {
                write!(f, "No container height specified")
            }
            LayoutError::InvalidRequestSize { width, height } => {
                write!(f, "Invalid request size ({width:}x{height:})")
            }
            LayoutError::InvalidRequestPriority { priority } => {
                write!(f, "Invalid request priority ({priority:})")
            }
            LayoutError::InvalidRequestDuration { frame_duration } => {
                write!(f, "Invalid request duration ({frame_duration:})")
            }
            LayoutError::NoRequestWidth => {
                write!(f, "No request width specified")
            }
            LayoutError::NoRequestHeight => {
                write!(f, "No request height specified")
            }
            LayoutError::NoRequestDuration => {
                write!(f, "No request duration specified")
            }
            LayoutError::NoRequestContents => {
                write!(f, "No request contents specified")
            }
        }
    }
}

impl Error for LayoutError {}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

#[non_exhaustive]
#[derive(Debug, Copy, Clone, Default)]
pub enum VerticalAlignment {
    #[default]
    Random,
    FromTop,
    FromBottom,
}

#[non_exhaustive]
#[derive(Debug, Copy, Clone, Default)]
pub enum LayoutDensity {
    /// Multiple layout boxes per scanline
    #[default]
    Dense,
    /// One layout box per scanline
    Sparse,
}

#[non_exhaustive]
#[derive(Debug, Copy, Clone, Default)]
pub enum SpeedAdjustment {
    #[default]
    None,
    /// Speeds up layout requests based on an exponential `e^(pending_requests / factor)` curve.
    /// Larger factors result in more gradual request catch-ups.
    Exponential { factor: f64 },
}

#[non_exhaustive]
#[derive(Debug, Copy, Clone, Default, Eq, PartialEq)]
pub enum Direction {
    #[default]
    RightToLeft,
    LeftToRight,
}

#[derive(Debug, PartialEq, Eq)]
enum ExecutionState {
    Running,
    Suspended,
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

type OnStarted<'a, T> = Box<dyn FnMut(&T) + 'a>;
type OnFinished<'a, T> = Box<dyn FnMut(&T) + 'a>;

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

pub struct LayoutRequestBuilder<'a, T> {
    width: Option<Pixels>,
    height: Option<Pixels>,
    frame_duration: Option<Frames>,
    vertical_alignment: Option<VerticalAlignment>,
    priority: Option<Priority>,
    direction: Option<Direction>,
    speed_adjustment: Option<SpeedAdjustment>,
    contents: Option<T>,
    on_started: Option<OnStarted<'a, T>>,
    on_finished: Option<OnFinished<'a, T>>,
}

impl<'a, T> LayoutRequestBuilder<'a, T> {
    fn new() -> LayoutRequestBuilder<'a, T> {
        LayoutRequestBuilder {
            width: None,
            height: None,
            frame_duration: None,
            vertical_alignment: None,
            priority: None,
            direction: None,
            speed_adjustment: None,
            contents: None,
            on_started: None,
            on_finished: None,
        }
    }

    pub fn size(mut self, width: Pixels, height: Pixels) -> LayoutRequestBuilder<'a, T> {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    pub fn width(mut self, width: Pixels) -> LayoutRequestBuilder<'a, T> {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: Pixels) -> LayoutRequestBuilder<'a, T> {
        self.height = Some(height);
        self
    }

    pub fn frame_duration(mut self, frame_duration: Frames) -> LayoutRequestBuilder<'a, T> {
        self.frame_duration = Some(frame_duration);
        self
    }

    pub fn vertical_alignment(mut self, vertical_alignment: VerticalAlignment) -> LayoutRequestBuilder<'a, T> {
        self.vertical_alignment = Some(vertical_alignment);
        self
    }

    pub fn priority(mut self, priority: Priority) -> LayoutRequestBuilder<'a, T> {
        self.priority = Some(priority);
        self
    }

    pub fn direction(mut self, direction: Direction) -> LayoutRequestBuilder<'a, T> {
        self.direction = Some(direction);
        self
    }

    pub fn speed_adjustment(mut self, speed_adjustment: SpeedAdjustment) -> LayoutRequestBuilder<'a, T> {
        self.speed_adjustment = Some(speed_adjustment);
        self
    }

    pub fn contents(mut self, contents: T) -> LayoutRequestBuilder<'a, T> {
        self.contents = Some(contents);
        self
    }

    pub fn on_started(mut self, on_started: OnStarted<'a, T>) -> LayoutRequestBuilder<'a, T> {
        self.on_started = Some(on_started);
        self
    }

    pub fn on_finished(mut self, on_finished: OnFinished<'a, T>) -> LayoutRequestBuilder<'a, T> {
        self.on_finished = Some(on_finished);
        self
    }

    pub fn build(self) -> Result<LayoutRequest<'a, T>, LayoutError> {
        let LayoutRequestBuilder {
            width,
            height,
            frame_duration,
            vertical_alignment,
            priority,
            direction,
            speed_adjustment,
            contents,
            on_started,
            on_finished,
        } = self;

        if let (Some(width), Some(height)) = (width, height) {
            if (width <= 0) || (height <= 0) {
                return Err(LayoutError::InvalidRequestSize { width, height });
            }
        }

        if let Some(frame_duration) = frame_duration {
            if frame_duration <= 0 {
                return Err(LayoutError::InvalidRequestDuration { frame_duration });
            }
        }

        Ok(LayoutRequest {
            width: width.ok_or(LayoutError::NoRequestWidth)?,
            height: height.ok_or(LayoutError::NoRequestHeight)?,
            frame_duration: frame_duration.ok_or(LayoutError::NoRequestDuration)?,
            vertical_alignment,
            priority,
            direction,
            speed_adjustment,
            contents: contents.ok_or(LayoutError::NoRequestContents)?,
            on_started,
            on_finished,
        })
    }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

pub struct LayoutRequest<'a, T> {
    width: Pixels,
    height: Pixels,
    frame_duration: Frames,
    vertical_alignment: Option<VerticalAlignment>,
    priority: Option<Priority>,
    direction: Option<Direction>,
    speed_adjustment: Option<SpeedAdjustment>,
    contents: T,
    on_started: Option<OnStarted<'a, T>>,
    on_finished: Option<OnFinished<'a, T>>,
}

impl<'a, T> LayoutRequest<'a, T> {
    pub fn builder() -> LayoutRequestBuilder<'a, T> {
        LayoutRequestBuilder::new()
    }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

struct LayoutBox<'a, T> {
    width: Pixels,
    height: Pixels,
    top: Pixels,
    frame_start: Frames,
    frame_duration: Frames,
    direction: Direction,
    contents: T,
    on_started: Option<OnStarted<'a, T>>,
    on_finished: Option<OnFinished<'a, T>>,
}

impl<'a, T> LayoutBox<'a, T> {
    fn left(&self, container: &LayoutContainer<T>) -> Pixels {
        let t = (container.frame_current - self.frame_start) as f64 / self.frame_duration as f64;

        match self.direction {
            Direction::RightToLeft => (container.width as f64 - (t * (container.width + self.width) as f64)) as Pixels,
            Direction::LeftToRight => (t * (container.width + self.width) as f64) as Pixels - self.width,
        }
    }

    fn right(&self, container: &LayoutContainer<T>) -> Pixels {
        self.left(container) + self.width
    }

    fn emit_on_started(&mut self) {
        if let Some(on_started) = &mut self.on_started {
            on_started(&self.contents);
        }
    }

    fn emit_on_finished(&mut self) {
        if let Some(on_finished) = &mut self.on_finished {
            on_finished(&self.contents);
        }
    }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

#[derive(Debug)]
pub struct LayoutContainerBuilder<T> {
    width: Option<Pixels>,
    height: Option<Pixels>,
    priority_class_count: usize,
    vertical_spacing: Pixels,
    horizontal_spacing: Pixels,
    vertical_alignment: VerticalAlignment,
    layout_density: LayoutDensity,
    direction: Direction,
    speed_adjustment: SpeedAdjustment,
    contents_type: PhantomData<T>,
}

impl<'a, T> LayoutContainerBuilder<T> {
    fn new() -> LayoutContainerBuilder<T> {
        LayoutContainerBuilder {
            width: None,
            height: None,
            priority_class_count: 1,
            vertical_spacing: 0,
            horizontal_spacing: 0,
            vertical_alignment: VerticalAlignment::default(),
            layout_density: LayoutDensity::default(),
            direction: Direction::default(),
            speed_adjustment: SpeedAdjustment::default(),
            contents_type: PhantomData,
        }
    }

    pub fn size(mut self, width: Pixels, height: Pixels) -> LayoutContainerBuilder<T> {
        self.width = Some(width);
        self.height = Some(height);
        self
    }

    pub fn width(mut self, width: Pixels) -> LayoutContainerBuilder<T> {
        self.width = Some(width);
        self
    }

    pub fn height(mut self, height: Pixels) -> LayoutContainerBuilder<T> {
        self.height = Some(height);
        self
    }

    pub fn priority_class_count(mut self, priority_class_count: usize) -> LayoutContainerBuilder<T> {
        self.priority_class_count = priority_class_count;
        self
    }

    pub fn vertical_spacing(mut self, vertical_spacing: Pixels) -> LayoutContainerBuilder<T> {
        self.vertical_spacing = vertical_spacing;
        self
    }

    pub fn horizontal_spacing(mut self, horizontal_spacing: Pixels) -> LayoutContainerBuilder<T> {
        self.horizontal_spacing = horizontal_spacing;
        self
    }

    pub fn vertical_alignment(mut self, vertical_alignment: VerticalAlignment) -> LayoutContainerBuilder<T> {
        self.vertical_alignment = vertical_alignment;
        self
    }

    pub fn layout_density(mut self, layout_density: LayoutDensity) -> LayoutContainerBuilder<T> {
        self.layout_density = layout_density;
        self
    }

    pub fn direction(mut self, direction: Direction) -> LayoutContainerBuilder<T> {
        self.direction = direction;
        self
    }

    pub fn speed_adjustment(mut self, speed_adjustment: SpeedAdjustment) -> LayoutContainerBuilder<T> {
        self.speed_adjustment = speed_adjustment;
        self
    }

    pub fn build(self) -> Result<LayoutContainer<'a, T>, LayoutError> {
        let LayoutContainerBuilder {
            width,
            height,
            priority_class_count,
            vertical_spacing,
            horizontal_spacing,
            vertical_alignment,
            layout_density,
            direction,
            speed_adjustment,
            ..
        } = self;

        if let (Some(width), Some(height)) = (width, height) {
            if (width <= 0) || (height <= 0) {
                return Err(LayoutError::InvalidContainerSize { width, height });
            }
        }

        if priority_class_count == 0 {
            return Err(LayoutError::InvalidContainerPriorityClassCount { priority_class_count });
        }

        Ok(LayoutContainer {
            width: width.ok_or(LayoutError::NoContainerWidth)?,
            height: height.ok_or(LayoutError::NoContainerHeight)?,
            frame_current: 0,
            priority_class_count,
            layout_requests: (0..priority_class_count).map(|_| VecDeque::new()).collect(),
            layout_boxes: Vec::new(),
            vertical_spacing,
            horizontal_spacing,
            vertical_alignment,
            layout_density,
            direction,
            speed_adjustment,
            execution_state: ExecutionState::Running,
        })
    }
}

// - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -

pub struct LayoutContainer<'a, T> {
    width: Pixels,
    height: Pixels,
    frame_current: Frames,
    priority_class_count: usize,
    layout_requests: Vec<VecDeque<LayoutRequest<'a, T>>>,
    layout_boxes: Vec<LayoutBox<'a, T>>,
    vertical_spacing: Pixels,
    horizontal_spacing: Pixels,
    vertical_alignment: VerticalAlignment,
    layout_density: LayoutDensity,
    direction: Direction,
    speed_adjustment: SpeedAdjustment,
    execution_state: ExecutionState,
}

#[derive(Debug, PartialEq, Eq)]
enum LayoutProcessingResult {
    Finished,
    Incomplete,
}

impl<'a, T> LayoutContainer<'a, T> {
    pub fn builder() -> LayoutContainerBuilder<T> {
        LayoutContainerBuilder::new()
    }

    pub fn request(&mut self, layout_request: LayoutRequest<'a, T>) -> Result<(), LayoutError> {
        let priority = layout_request.priority.unwrap_or(0);

        if priority >= self.priority_class_count {
            return Err(LayoutError::InvalidRequestPriority { priority });
        }

        self.layout_requests[priority].push_back(layout_request);
        Ok(())
    }

    fn purge_elapsed_boxes(&mut self) {
        self.layout_boxes
            .iter_mut()
            .filter(|layout_box| self.frame_current >= layout_box.frame_start + layout_box.frame_duration)
            .for_each(LayoutBox::emit_on_finished);

        self.layout_boxes
            .retain(|layout_box| self.frame_current < layout_box.frame_start + layout_box.frame_duration);
    }

    fn process_layout_requests(&mut self, priority: Priority) -> LayoutProcessingResult {
        while let Some(layout_request) = self.layout_requests[priority].pop_front() {
            // Skip too tall requests
            if layout_request.height > self.height - (self.vertical_spacing * 2) {
                continue;
            }

            // Skip degenerate sized requests
            if (layout_request.width <= 0) || (layout_request.height <= 0) {
                continue;
            }

            // Skip requests with invalid duration
            if layout_request.frame_duration <= 0 {
                continue;
            }

            // Automatic layout speed adjustment
            let speed_adjustment = layout_request.speed_adjustment.unwrap_or(self.speed_adjustment);

            let adjusted_frame_duration = match speed_adjustment {
                SpeedAdjustment::None => layout_request.frame_duration,
                SpeedAdjustment::Exponential { factor } => {
                    let speed_adjustment_factor = ((self.pending_requests_count() as f64) / factor).exp();
                    ((layout_request.frame_duration as f64) / speed_adjustment_factor) as isize
                }
            };

            // Request direction fallback
            let request_direction = layout_request.direction.unwrap_or(self.direction);

            // Get the list of all vertical ranges that messages occupy
            let occupied_vertical_ranges = {
                let mut vertical_ranges = self
                    .layout_boxes
                    .iter()
                    .filter(|layout_box| match self.layout_density {
                        LayoutDensity::Sparse => true,
                        LayoutDensity::Dense => {
                            if layout_box.direction == request_direction {
                                let remaining_time =
                                    layout_box.frame_duration - (self.frame_current - layout_box.frame_start);

                                match layout_box.direction {
                                    Direction::RightToLeft => {
                                        let n = self.width as f64
                                            - (remaining_time as f64 / adjusted_frame_duration as f64)
                                                * (self.width as f64 + layout_request.width as f64);

                                        (n < self.horizontal_spacing as f64)
                                            || (layout_box.right(self) > self.width - self.horizontal_spacing)
                                    }
                                    Direction::LeftToRight => {
                                        let n = (remaining_time as f64 / adjusted_frame_duration as f64)
                                            * (self.width as f64 + layout_request.width as f64);

                                        (n > (self.width - self.horizontal_spacing) as f64)
                                            || (layout_box.left(self) < self.horizontal_spacing)
                                    }
                                }
                            } else {
                                true
                            }
                        }
                    })
                    .map(|layout_box| {
                        (
                            layout_box.top - self.vertical_spacing,
                            layout_box.top + layout_box.height + self.vertical_spacing,
                        )
                    })
                    .collect::<Vec<_>>();

                vertical_ranges.sort();
                vertical_ranges.insert(0, (isize::MIN, self.vertical_spacing));
                vertical_ranges.push((self.height - self.vertical_spacing, isize::MAX));

                vertical_ranges
                    .into_iter()
                    .fold(Vec::new(), |mut results, range| -> Vec<(Pixels, Pixels)> {
                        if let Some(last_range) = results.last_mut() {
                            if last_range.1 < range.0 {
                                results.push(range);
                            } else if last_range.1 <= range.1 {
                                last_range.1 = range.1;
                            }
                        } else {
                            results.push(range);
                        }
                        results
                    })
            };

            let available_gaps = occupied_vertical_ranges
                .windows(2)
                // Get the gap between the two occupied ranges
                .map(|w| (w[0].1, w[1].0))
                // Is the gap tall enough?
                .filter(|(y1, y2)| y2 - y1 >= layout_request.height)
                .collect::<Vec<_>>();

            let vertical_alignment = layout_request.vertical_alignment.unwrap_or(self.vertical_alignment);

            let layout_box_top = match vertical_alignment {
                VerticalAlignment::FromTop => available_gaps.first().map(|&(y, _)| y),
                VerticalAlignment::FromBottom => available_gaps.last().map(|&(_, y)| y - layout_request.height),
                VerticalAlignment::Random => available_gaps.iter().choose(&mut rand::rng()).map(|&(y1, y2)| {
                    let gap_height = y2 - y1;

                    if gap_height == layout_request.height {
                        y1
                    } else {
                        y1 + rand::rng().random_range(0..(gap_height - layout_request.height) as i32) as isize
                    }
                }),
            };

            if let Some(top) = layout_box_top {
                let LayoutRequest {
                    width,
                    height,
                    contents,
                    on_started,
                    on_finished,
                    ..
                } = layout_request;

                let mut layout_box = LayoutBox {
                    width,
                    height,
                    top,
                    frame_start: self.frame_current,
                    frame_duration: adjusted_frame_duration,
                    direction: request_direction,
                    contents,
                    on_started,
                    on_finished,
                };

                layout_box.emit_on_started();
                self.layout_boxes.push(layout_box);
            } else {
                // Abort and try the request next tick
                self.layout_requests[priority].push_front(layout_request);
                return LayoutProcessingResult::Incomplete;
            }
        }

        LayoutProcessingResult::Finished
    }

    pub fn tick(&mut self) {
        self.frame_current += 1;
        self.purge_elapsed_boxes();

        if self.execution_state == ExecutionState::Running {
            for priority in 0..self.priority_class_count {
                if self.process_layout_requests(priority) == LayoutProcessingResult::Incomplete {
                    break;
                }
            }
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (Pixels, Pixels, Pixels, Pixels, &T)> {
        self.layout_boxes.iter().map(move |layout_box| {
            (
                layout_box.left(self),
                layout_box.top,
                layout_box.width,
                layout_box.height,
                &layout_box.contents,
            )
        })
    }

    pub fn clear_layout(&mut self) {
        self.layout_boxes.clear();
    }

    pub fn clear_requests(&mut self) {
        for priority in 0..self.priority_class_count {
            self.layout_requests[priority].clear();
        }
    }

    pub fn pending_requests_count(&self) -> usize {
        self.layout_requests.iter().map(VecDeque::len).sum()
    }

    pub fn suspend_requests(&mut self) {
        self.execution_state = ExecutionState::Suspended;
    }

    pub fn resume_requests(&mut self) {
        self.execution_state = ExecutionState::Running;
    }
}
