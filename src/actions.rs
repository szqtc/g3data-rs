//! Keyboard-reachable actions, mirroring the menu entries of the original.

use gpui::actions;

actions!(
    g3data,
    [
        Open,
        SaveAs,
        CloseImage,
        CloseWindow,
        ToggleFullScreen,
        ZoomIn,
        ZoomOut,
        ZoomToFit,
        About,
        PasteImage,
        CaptureScreen,
        SetControlPoint1,
        SetControlPoint2,
        SetControlPoint3,
        SetControlPoint4,
        NudgeLeft,
        NudgeRight,
        NudgeUp,
        NudgeDown,
        PlacePoint,
        Quit,
    ]
);
