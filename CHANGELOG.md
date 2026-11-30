Changelog
=========

2.0.0
-----

### Breaking changes

- Updated linesweeper to 0.5.0, and kurbo to 0.13 to match it.
- `booleanOperation` output keeps quadratic segments as `QuadTo` instead of
  converting them to cubic `CurveTo`.
- `booleanOperation` output contours are reversed compared with 1.0.0, to match
  kurbo's conventions: in a y-up coordinate system outer contours are now
  counter-clockwise (positive area) and holes clockwise.
- `booleanOperation` uses linesweeper's new approximate output mode, which
  avoids slow cases and needless curve subdivisions but only guarantees that
  output contours are disjoint or nested up to a small tolerance.

1.0.0
-----

- Initial release.
