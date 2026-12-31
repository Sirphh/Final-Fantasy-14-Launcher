#pragma once
class QQuickWindow;

/// Moves boxes, icons and lines of text onto whole pixels of the screen, which keeps
/// them sharp. Layouts round to whole lengths of the interface, but its size setting,
/// Home and the display scale those. Call this before each frame, once everything has
/// its place.
void align(QQuickWindow *window);
