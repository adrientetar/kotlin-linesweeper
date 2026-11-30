use kurbo::{BezPath, PathEl, Point, Shape};
use linesweeper::{binary_op_with_eps, BinaryOp, Error as LsError, FillRule as LsFillRule};
use std::sync::Mutex;

#[derive(uniffi::Object)]
pub struct BezierPath {
    path: Mutex<BezPath>,
}

#[derive(uniffi::Enum)]
pub enum BooleanOperation {
    Union,
    Intersection,
    Difference,
    Xor,
}

#[derive(uniffi::Enum)]
pub enum FillRule {
    EvenOdd,
    NonZero,
}

#[derive(uniffi::Enum)]
pub enum PathSegment {
    MoveTo { x: f64, y: f64 },
    LineTo { x: f64, y: f64 },
    QuadTo { cp_x: f64, cp_y: f64, x: f64, y: f64 },
    CurveTo { cp1_x: f64, cp1_y: f64, cp2_x: f64, cp2_y: f64, x: f64, y: f64 },
    ClosePath,
}

#[derive(uniffi::Error, thiserror::Error, Debug)]
pub enum LineSweeperError {
    #[error("Input contained infinite values")]
    InfiniteInput,
    #[error("Input contained NaN values")]
    NaNInput,
    #[error("Linesweeper internal error: {0}")]
    InternalError(String),
}

impl From<LsError> for LineSweeperError {
    fn from(err: LsError) -> Self {
        match err {
            LsError::Infinity => LineSweeperError::InfiniteInput,
            LsError::NaN => LineSweeperError::NaNInput,
            _ => LineSweeperError::InternalError(format!("{:?}", err)),
        }
    }
}

impl From<BooleanOperation> for BinaryOp {
    fn from(op: BooleanOperation) -> Self {
        match op {
            BooleanOperation::Union => BinaryOp::Union,
            BooleanOperation::Intersection => BinaryOp::Intersection,
            BooleanOperation::Difference => BinaryOp::Difference,
            BooleanOperation::Xor => BinaryOp::Xor,
        }
    }
}

impl From<FillRule> for LsFillRule {
    fn from(rule: FillRule) -> Self {
        match rule {
            FillRule::EvenOdd => LsFillRule::EvenOdd,
            FillRule::NonZero => LsFillRule::NonZero,
        }
    }
}

#[uniffi::export]
impl BezierPath {
    /// Create a new empty BezierPath
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self {
            path: Mutex::new(BezPath::new()),
        }
    }
}

impl BezierPath {
    /// Create a BezierPath from an existing kurbo BezPath
    fn from_kurbo_path(kurbo_path: BezPath) -> Self {
        Self {
            path: Mutex::new(kurbo_path),
        }
    }
}

#[uniffi::export]
impl BezierPath {

    /// Move to a point without drawing
    pub fn move_to(&self, x: f64, y: f64) {
        self.path.lock().unwrap().move_to(Point::new(x, y));
    }

    /// Draw a line to a point
    pub fn line_to(&self, x: f64, y: f64) {
        self.path.lock().unwrap().line_to(Point::new(x, y));
    }

    /// Draw a cubic Bezier curve
    pub fn curve_to(&self, cp1_x: f64, cp1_y: f64, cp2_x: f64, cp2_y: f64, x: f64, y: f64) {
        self.path.lock().unwrap().curve_to(
            Point::new(cp1_x, cp1_y),
            Point::new(cp2_x, cp2_y),
            Point::new(x, y),
        );
    }

    /// Draw a quadratic Bezier curve
    pub fn quad_to(&self, cp_x: f64, cp_y: f64, x: f64, y: f64) {
        self.path.lock().unwrap().quad_to(
            Point::new(cp_x, cp_y),
            Point::new(x, y),
        );
    }

    /// Close the current path
    pub fn close_path(&self) {
        self.path.lock().unwrap().close_path();
    }

    /// Get all segments in the path
    pub fn get_segments(&self) -> Vec<PathSegment> {
        let path = self.path.lock().unwrap();
        let mut segments = Vec::new();

        for el in path.elements() {
            match el {
                PathEl::MoveTo(p) => {
                    segments.push(PathSegment::MoveTo { x: p.x, y: p.y });
                }
                PathEl::LineTo(p) => {
                    segments.push(PathSegment::LineTo { x: p.x, y: p.y });
                }
                PathEl::QuadTo(p1, p2) => {
                    segments.push(PathSegment::QuadTo {
                        cp_x: p1.x,
                        cp_y: p1.y,
                        x: p2.x,
                        y: p2.y,
                    });
                }
                PathEl::CurveTo(p1, p2, p3) => {
                    segments.push(PathSegment::CurveTo {
                        cp1_x: p1.x,
                        cp1_y: p1.y,
                        cp2_x: p2.x,
                        cp2_y: p2.y,
                        x: p3.x,
                        y: p3.y,
                    });
                }
                PathEl::ClosePath => {
                    segments.push(PathSegment::ClosePath);
                }
            }
        }

        segments
    }
}

impl BezierPath {
    /// Get a clone of the internal kurbo path
    fn to_kurbo_path(&self) -> BezPath {
        self.path.lock().unwrap().clone()
    }
}

/// Validates the input and returns the accuracy `linesweeper::binary_op` would use for it.
fn default_eps(paths: &[&BezPath]) -> Result<f64, LineSweeperError> {
    // Check every coordinate: the bounding box ignores NaN, and linesweeper panics on it.
    let coords = || {
        paths
            .iter()
            .flat_map(|p| p.elements())
            .flat_map(|el| match *el {
                PathEl::MoveTo(p) | PathEl::LineTo(p) => vec![p],
                PathEl::QuadTo(p1, p2) => vec![p1, p2],
                PathEl::CurveTo(p1, p2, p3) => vec![p1, p2, p3],
                PathEl::ClosePath => vec![],
            })
            .flat_map(|p| [p.x, p.y])
    };
    if coords().any(f64::is_nan) {
        return Err(LineSweeperError::NaNInput);
    }
    if coords().any(f64::is_infinite) {
        return Err(LineSweeperError::InfiniteInput);
    }
    let bbox = paths
        .iter()
        .map(|p| p.bounding_box())
        .reduce(|a, b| a.union(b))
        .unwrap_or_default();
    let min = bbox.min_x().min(bbox.min_y());
    let max = bbox.max_x().max(bbox.max_y());
    Ok((min.abs().max(max.abs()) * (f64::EPSILON * 64.0)).max(1e-6))
}

fn convert_contours_to_paths(contours: linesweeper::topology::Contours) -> Vec<BezierPath> {
    contours
        .contours()
        .map(|contour| {
            BezierPath::from_kurbo_path(contour.path.clone())
        })
        .collect()
}

// Create a wrapper for the result since UniFFI doesn't support Vec<Object>
#[derive(uniffi::Record)]
pub struct BooleanOperationResult {
    pub paths: Vec<std::sync::Arc<BezierPath>>,
}

#[uniffi::export]
pub fn boolean_operation(
    path_a: &BezierPath,
    path_b: &BezierPath,
    operation: BooleanOperation,
    fill_rule: FillRule,
) -> Result<BooleanOperationResult, LineSweeperError> {
    // Convert our paths to kurbo paths
    let kurbo_a = path_a.to_kurbo_path();
    let kurbo_b = path_b.to_kurbo_path();

    let eps = default_eps(&[&kurbo_a, &kurbo_b])?;
    let result = binary_op_with_eps(
        &kurbo_a,
        &kurbo_b,
        LsFillRule::from(fill_rule),
        BinaryOp::from(operation),
        eps,
    )?;

    // Convert results back to our BezierPath type
    let paths = convert_contours_to_paths(result)
        .into_iter()
        .map(std::sync::Arc::new)
        .collect();

    Ok(BooleanOperationResult { paths })
}

// Generate the UniFFI scaffolding
uniffi::setup_scaffolding!();
