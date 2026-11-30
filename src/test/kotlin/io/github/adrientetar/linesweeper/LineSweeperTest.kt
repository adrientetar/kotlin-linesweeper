package io.github.adrientetar.linesweeper

import com.google.common.truth.Truth.assertThat
import java.util.Locale
import kotlin.test.Test

class LineSweeperTest {

    // Two 20×20 squares overlapping in a 10×10 square.
    private val a = rect(0.0, 0.0, 20.0, 20.0)
    private val b = rect(10.0, 10.0, 30.0, 30.0)

    @Test
    fun testOperationsProduceExpectedRegions() {
        assertThat(areas(booleanOperation(a, b, BooleanOperation.UNION, FillRule.NON_ZERO)))
            .containsExactly(700.0)
        assertThat(areas(booleanOperation(a, b, BooleanOperation.INTERSECTION, FillRule.NON_ZERO)))
            .containsExactly(100.0)
        assertThat(areas(booleanOperation(a, b, BooleanOperation.DIFFERENCE, FillRule.NON_ZERO)))
            .containsExactly(300.0)
        assertThat(areas(booleanOperation(a, b, BooleanOperation.XOR, FillRule.NON_ZERO)))
            .containsExactly(300.0, 300.0)

        val far = rect(50.0, 0.0, 60.0, 10.0)
        assertThat(areas(booleanOperation(a, far, BooleanOperation.INTERSECTION, FillRule.NON_ZERO)))
            .isEmpty()
        assertThat(areas(booleanOperation(BezierPath(), BezierPath(), BooleanOperation.UNION, FillRule.NON_ZERO)))
            .isEmpty()
    }

    @Test
    fun testFillRuleAndOutputDirection() {
        // Two nested squares drawn in the same direction: non-zero fills the inner one,
        // even-odd makes it a hole. Outer contours come out counter-clockwise in a y-up
        // system (positive area), holes clockwise, whatever the input direction.
        val nested = BezierPath().apply {
            addRect(0.0, 0.0, 30.0, 30.0, clockwise = true)
            addRect(10.0, 10.0, 20.0, 20.0, clockwise = true)
        }
        assertThat(areas(booleanOperation(nested, BezierPath(), BooleanOperation.UNION, FillRule.NON_ZERO)))
            .containsExactly(900.0)
        assertThat(areas(booleanOperation(nested, BezierPath(), BooleanOperation.UNION, FillRule.EVEN_ODD)))
            .containsExactly(900.0, -100.0)
    }

    @Test
    fun testCurvesArePreserved() {
        // Untouched curves come back with the same control points, reversed.
        val cubic = BezierPath().apply {
            moveTo(0.0, 0.0)
            curveTo(0.0, 10.0, 10.0, 10.0, 10.0, 0.0)
            closePath()
        }
        assertThat(booleanOperation(cubic, BezierPath(), BooleanOperation.UNION, FillRule.NON_ZERO).segments())
            .contains(PathSegment.CurveTo(10.0, 10.0, 0.0, 10.0, 0.0, 0.0))

        val quad = BezierPath().apply {
            moveTo(0.0, 0.0)
            quadTo(50.0, 100.0, 100.0, 0.0)
            closePath()
        }
        val segments = booleanOperation(quad, BezierPath(), BooleanOperation.UNION, FillRule.NON_ZERO).segments()
        assertThat(segments).contains(PathSegment.QuadTo(50.0, 100.0, 0.0, 0.0))
        assertThat(segments.filterIsInstance<PathSegment.CurveTo>()).isEmpty()
    }

    @Test
    fun testCurvesAreIntersected() {
        // Two radius-10 circles made of cubics, 10 apart: every crossing is curve–curve.
        // The curves are split where the circles cross, at (5, ±8.662).
        val left = circle(0.0, 0.0, 10.0)
        val right = circle(10.0, 0.0, 10.0)
        assertThat(svg(booleanOperation(left, right, BooleanOperation.INTERSECTION, FillRule.NON_ZERO)))
            .isEqualTo(
                "M0 0 C0 -3.701 2.011 -6.933 5 -8.662 C7.989 -6.933 10 -3.701 10 0 " +
                    "C10 3.701 7.989 6.933 5 8.662 C2.011 6.933 0 3.701 0 0 Z"
            )
        // Untouched quarter arcs keep their exact control points. "L5 -8.662" is a ~1e-10
        // segment linesweeper leaves at one crossing.
        assertThat(svg(booleanOperation(left, right, BooleanOperation.UNION, FillRule.NON_ZERO)))
            .isEqualTo(
                "M-10 0 C-10 -5.523 -5.523 -10 0 -10 C1.821 -10 3.529 -9.513 5 -8.662 L5 -8.662 " +
                    "C6.471 -9.513 8.179 -10 10 -10 C15.523 -10 20 -5.523 20 0 C20 5.523 15.523 10 10 10 " +
                    "C8.179 10 6.471 9.513 5 8.662 C3.529 9.513 1.821 10 0 10 C-5.523 10 -10 5.523 -10 0 Z"
            )
    }

    @Test
    fun testGetSegmentsReturnsWhatWasBuilt() {
        val path = BezierPath().apply {
            moveTo(0.0, 0.0)
            lineTo(1.0, 0.0)
            quadTo(1.5, 0.5, 2.0, 0.0)
            curveTo(2.5, 0.0, 3.0, 0.5, 3.0, 1.0)
            closePath()
        }
        assertThat(path.getSegments()).containsExactly(
            PathSegment.MoveTo(0.0, 0.0),
            PathSegment.LineTo(1.0, 0.0),
            PathSegment.QuadTo(1.5, 0.5, 2.0, 0.0),
            PathSegment.CurveTo(2.5, 0.0, 3.0, 0.5, 3.0, 1.0),
            PathSegment.ClosePath,
        ).inOrder()
    }

    @Test
    fun testInvalidInput() {
        // NaN in the middle of a contour (linesweeper itself would panic on it).
        val nan = BezierPath().apply {
            moveTo(0.0, 0.0)
            lineTo(Double.NaN, 5.0)
            lineTo(5.0, 5.0)
            closePath()
        }
        val infinite = rect(0.0, 0.0, Double.POSITIVE_INFINITY, 1.0)
        val open = BezierPath().apply {
            moveTo(0.0, 0.0)
            lineTo(10.0, 0.0)
            lineTo(10.0, 10.0)
        }

        for ((path, expected) in listOf(
            nan to LineSweeperException.NaNInput::class,
            infinite to LineSweeperException.InfiniteInput::class,
            open to LineSweeperException.InternalException::class,
        )) {
            assertThat(runCatching { booleanOperation(path, a, BooleanOperation.UNION, FillRule.NON_ZERO) }
                .exceptionOrNull()).isInstanceOf(expected.java)
            assertThat(runCatching { a.isDisjointFrom(path, FillRule.NON_ZERO) }
                .exceptionOrNull()).isInstanceOf(expected.java)
            assertThat(runCatching { path.contourGroups(FillRule.NON_ZERO) }
                .exceptionOrNull()).isInstanceOf(expected.java)
        }
    }

    @Test
    fun testIsDisjointFromUsesFillRule() {
        // A small square inside the hole of a ring made of two same-direction squares.
        val ring = BezierPath().apply {
            addRect(0.0, 0.0, 30.0, 30.0)
            addRect(10.0, 10.0, 20.0, 20.0)
        }
        val inHole = rect(12.0, 12.0, 18.0, 18.0)
        assertThat(ring.isDisjointFrom(inHole, FillRule.EVEN_ODD)).isTrue()
        assertThat(ring.isDisjointFrom(inHole, FillRule.NON_ZERO)).isFalse()
    }

    @Test
    fun testContourGroups() {
        val path = BezierPath().apply {
            addRect(0.0, 0.0, 10.0, 10.0)
            addRect(50.0, 0.0, 60.0, 10.0, clockwise = true)
            addRect(5.0, 5.0, 15.0, 15.0)
            addRect(100.0, 0.0, 110.0, 10.0, clockwise = true)
            addRect(102.0, 2.0, 108.0, 8.0)
        }

        assertThat(path.contourGroups(FillRule.NON_ZERO)).containsExactly(
            ContourGroup(contours = listOf(0, 2), isSimple = false),
            ContourGroup(contours = listOf(1), isSimple = true),
            ContourGroup(contours = listOf(3, 4), isSimple = true),
        ).inOrder()
    }

    @Test
    fun testQueriesFollowCurves() {
        // Both squares are inside the circle's bounding box; only the second is inside the circle.
        val circle = circle(0.0, 0.0, 10.0)
        val outsideCurve = rect(8.0, 8.0, 9.0, 9.0)
        val insideCurve = rect(6.0, 6.0, 7.0, 7.0)
        assertThat(circle.isDisjointFrom(outsideCurve, FillRule.NON_ZERO)).isTrue()
        assertThat(circle.isDisjointFrom(insideCurve, FillRule.NON_ZERO)).isFalse()
        assertThat(circle.isDisjointFrom(circle(15.0, 0.0, 10.0), FillRule.NON_ZERO)).isFalse()

        val path = BezierPath().apply {
            addCircle(0.0, 0.0, 10.0)
            addRect(8.0, 8.0, 9.0, 9.0)
            addCircle(50.0, 0.0, 10.0)
            addCircle(50.0, 0.0, 5.0, clockwise = true)
            addCircle(100.0, 0.0, 10.0)
            addCircle(110.0, 0.0, 10.0)
        }
        assertThat(path.contourGroups(FillRule.NON_ZERO)).containsExactly(
            ContourGroup(contours = listOf(0), isSimple = true),
            ContourGroup(contours = listOf(1), isSimple = true),
            ContourGroup(contours = listOf(2, 3), isSimple = true),
            ContourGroup(contours = listOf(4, 5), isSimple = false),
        ).inOrder()
    }

    private fun BooleanOperationResult.segments(): List<PathSegment> =
        paths.flatMap { it.getSegments() }

    /** Signed area of each output contour (polygons only), checking each is one closed contour. */
    private fun areas(result: BooleanOperationResult): List<Double> = result.paths.map { path ->
        val segments = path.getSegments()
        assertThat(segments.first()).isInstanceOf(PathSegment.MoveTo::class.java)
        assertThat(segments.last()).isEqualTo(PathSegment.ClosePath)
        assertThat(segments.filterIsInstance<PathSegment.MoveTo>()).hasSize(1)
        val points = segments.mapNotNull {
            when (it) {
                is PathSegment.MoveTo -> it.x to it.y
                is PathSegment.LineTo -> it.x to it.y
                is PathSegment.ClosePath -> null
                else -> error("unexpected curve: $it")
            }
        }
        points.indices.sumOf { i ->
            val (x0, y0) = points[i]
            val (x1, y1) = points[(i + 1) % points.size]
            x0 * y1 - x1 * y0
        } / 2
    }

    /** SVG path data for the result, rounded to 3 decimals. */
    private fun svg(result: BooleanOperationResult): String = result.segments().joinToString(" ") {
        fun n(vararg values: Double) = values.joinToString(" ") { v ->
            "%.3f".format(Locale.ROOT, v).trimEnd('0').trimEnd('.').replace("-0", "0").ifEmpty { "0" }
        }
        when (it) {
            is PathSegment.MoveTo -> "M${n(it.x, it.y)}"
            is PathSegment.LineTo -> "L${n(it.x, it.y)}"
            is PathSegment.QuadTo -> "Q${n(it.cpX, it.cpY, it.x, it.y)}"
            is PathSegment.CurveTo -> "C${n(it.cp1X, it.cp1Y, it.cp2X, it.cp2Y, it.x, it.y)}"
            PathSegment.ClosePath -> "Z"
        }
    }

    private fun circle(cx: Double, cy: Double, r: Double): BezierPath =
        BezierPath().apply { addCircle(cx, cy, r) }

    /** Adds a circle made of four cubics, counter-clockwise in a y-up system unless [clockwise]. */
    private fun BezierPath.addCircle(cx: Double, cy: Double, r: Double, clockwise: Boolean = false) {
        val k = 0.5522847498 * r
        val s = if (clockwise) -1.0 else 1.0
        moveTo(cx + r, cy)
        curveTo(cx + r, cy + s * k, cx + k, cy + s * r, cx, cy + s * r)
        curveTo(cx - k, cy + s * r, cx - r, cy + s * k, cx - r, cy)
        curveTo(cx - r, cy - s * k, cx - k, cy - s * r, cx, cy - s * r)
        curveTo(cx + k, cy - s * r, cx + r, cy - s * k, cx + r, cy)
        closePath()
    }

    private fun rect(x0: Double, y0: Double, x1: Double, y1: Double): BezierPath =
        BezierPath().apply { addRect(x0, y0, x1, y1) }

    private fun BezierPath.addRect(
        x0: Double,
        y0: Double,
        x1: Double,
        y1: Double,
        clockwise: Boolean = false,
    ) {
        moveTo(x0, y0)
        if (clockwise) {
            lineTo(x0, y1)
            lineTo(x1, y1)
            lineTo(x1, y0)
        } else {
            lineTo(x1, y0)
            lineTo(x1, y1)
            lineTo(x0, y1)
        }
        closePath()
    }
}
