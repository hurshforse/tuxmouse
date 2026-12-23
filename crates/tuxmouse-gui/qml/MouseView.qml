// One view (top or left side) of the mouse illustration, drawn with
// QtQuick.Shapes from the Rust geometry (design units 100 x 140, scaled to
// fit). Every hotspot is its own Shape with FillContains hit-testing.
import QtQuick
import QtQuick.Shapes
import QtQuick.Controls as QQC2
import org.kde.kirigami as Kirigami

Item {
    id: view

    property string which: "top"
    property var geom            // illustration JSON
    property var leds: ({})      // {"logo","keys","glowStart","glow","level"}
    property color ringColor: "black"
    property int selected: -1
    property bool interactive: true
    property var describe: slot => ""
    property var buttonName: slot => ""
    signal picked(int slot)

    readonly property var part: geom ? geom[which] : null
    readonly property real s: Math.min(width / 100, height / 140)
    readonly property bool dark: Kirigami.Theme.backgroundColor.hslLightness < 0.5

    // Matte black body, readable on light and dark backgrounds.
    readonly property color bodyColor: dark ? "#2b2e33" : "#2a2c30"
    readonly property color bodyEdge: dark ? "#5a606a" : "#14161a"
    readonly property color seamColor: "#0c0d0f"
    readonly property color accent: Kirigami.Theme.highlightColor

    function tint(c, a) { return Qt.rgba(c.r, c.g, c.b, a); }
    function decorFill(kind) {
        switch (kind) {
        case "ridge": return "#1d1f23";
        case "cap": return "#202226";
        case "panel": return "#383a3d";
        case "channel": return "#1a1c1f";
        case "bezel": return "#1b1d20";
        case "rest": return "#3c4047";
        case "wheel": return "#16181b";
        case "emblem": return view.leds.logo || "#000000";
        case "texture": return "#4a4f57";
        default: return "transparent";
        }
    }
    function decorStroke(kind) {
        switch (kind) {
        case "ring": return view.ringColor;
        case "seam": return view.seamColor;
        case "tread": return "#3b3f46";
        case "gloss": return "#80ffffff";
        case "emblem": return "#55ffffff";
        case "cap":
        case "bezel": return "#0d0e10";
        default: return "transparent";
        }
    }
    function decorWidth(kind) {
        switch (kind) {
        case "ring": return 1.5;
        case "seam": return 0.6;
        case "tread": return 0.7;
        case "gloss": return 0.8;
        case "emblem": return 0.3;
        case "cap":
        case "bezel": return 0.6;
        default: return 0;
        }
    }

    Item {
        id: canvas
        width: 100
        height: 140
        x: Math.round((view.width - 100 * view.s) / 2)
        y: Math.round((view.height - 140 * view.s) / 2)
        transform: Scale { xScale: view.s; yScale: view.s }

        // Soft shadow under the body.
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            opacity: view.dark ? 0.5 : 0.18
            ShapePath {
                fillColor: "black"
                strokeColor: "transparent"
                PathSvg { path: view.part ? view.part.outline : "" }
            }
            transform: Translate { x: 1.2; y: 2.2 }
        }
        // Body.
        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeColor: view.bodyEdge
                strokeWidth: 0.8
                fillGradient: RadialGradient {
                    centerX: view.which === "top" ? 62 : 63
                    centerY: view.which === "top" ? 73 : 40
                    focalX: centerX
                    focalY: centerY
                    centerRadius: view.which === "top" ? 63 : 47
                    GradientStop { position: 0; color: "#68696a" }
                    GradientStop { position: 0.65; color: view.bodyColor }
                    GradientStop { position: 1; color: "#17181b" }
                }
                PathSvg { path: view.part ? view.part.outline : "" }
            }
        }
        // Decorations (ridge, bezel, wheel ring, emblem, underglow, ...).
        Repeater {
            model: view.part ? view.part.decor : []
            delegate: Shape {
                required property var modelData
                anchors.fill: parent
                preferredRendererType: Shape.CurveRenderer
                readonly property bool badge: modelData.kind === "emblem"
                readonly property bool side: view.which === "side"
                transform: [
                    Scale { xScale: badge && side ? 0.48 : 1; yScale: xScale },
                    Rotation { angle: badge && side ? 49 : 0 },
                    Translate {
                        x: badge ? (side ? 82 : 43) : 0
                        y: badge ? (side ? 49 : 102) : 0
                    }
                ]
                // Wheel halo.
                ShapePath {
                    strokeColor: modelData.kind === "ring" ? view.tint(view.ringColor, 0.35) : "transparent"
                    strokeWidth: 3.2
                    fillColor: "transparent"
                    joinStyle: ShapePath.RoundJoin
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: modelData.path }
                }
                ShapePath {
                    fillColor: view.decorFill(modelData.kind)
                    strokeColor: view.decorStroke(modelData.kind)
                    strokeWidth: view.decorWidth(modelData.kind)
                    joinStyle: ShapePath.RoundJoin
                    capStyle: ShapePath.RoundCap
                    PathSvg { path: modelData.path }
                }
                ShapePath {
                    id: shading
                    readonly property bool panel: modelData.kind === "panel"
                    readonly property bool cap: modelData.kind === "cap"
                    strokeColor: "transparent"
                    fillGradient: LinearGradient {
                        x1: shading.panel ? 20 : 45
                        x2: shading.panel ? 84 : 45
                        y1: shading.panel ? 8 : 0
                        y2: shading.panel ? 75 : 100
                        GradientStop { position: 0; color: "#30000000" }
                        GradientStop { position: 0.65; color: "#30ffffff" }
                        GradientStop { position: 1; color: "#48000000" }
                    }
                    PathSvg { path: shading.panel || shading.cap || modelData.kind === "rest" ? modelData.path : "" }
                }
            }
        }
        // A continuous rear diffuser with a softer reflection below the lip.
        Shape {
            id: strip
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            readonly property color start: view.leds.glowStart || "black"
            readonly property color end: view.leds.glow || "black"
            readonly property real level: view.leds.level ? view.leds.level[0] : 0
            ShapePath {
                fillColor: "transparent"
                strokeColor: view.tint(strip.end, 0.10 * strip.level)
                strokeWidth: 2.8
                joinStyle: ShapePath.RoundJoin
                PathSvg { path: view.part ? view.part.rearStrip : "" }
            }
            ShapePath {
                strokeColor: "transparent"
                fillGradient: LinearGradient {
                    x1: view.which === "top" ? 10 : 35
                    x2: 91
                    y1: 0
                    y2: 0
                    GradientStop { position: 0; color: strip.start }
                    GradientStop {
                        position: 0.5
                        // Keep the middle of the streaming strip as bright as its ends.
                        color: strip.start === strip.end ? strip.end : Qt.rgba(Math.min(strip.level, strip.start.r + strip.end.r),
                                       Math.min(strip.level, strip.start.g + strip.end.g),
                                       Math.min(strip.level, strip.start.b + strip.end.b), 1)
                    }
                    GradientStop { position: 1; color: strip.end }
                }
                PathSvg { path: view.part ? view.part.rearStrip : "" }
            }
        }
        // Buttons.
        Repeater {
            model: view.geom ? view.geom.hotspots.filter(h => h.view === view.which) : []
            delegate: Shape {
                id: hotspot
                required property var modelData
                readonly property bool isSel: view.selected === modelData.slot
                readonly property bool isHover: hover.hovered && view.interactive
                anchors.fill: parent
                containsMode: Shape.FillContains
                preferredRendererType: Shape.CurveRenderer
                Accessible.role: Accessible.Button
                Accessible.name: view.buttonName(modelData.slot)

                ShapePath {
                    fillColor: hotspot.isSel ? view.tint(view.accent, 0.55)
                              : hotspot.isHover ? view.tint(view.accent, 0.3)
                              : modelData.detached ? view.tint(Kirigami.Theme.textColor, 0.06)
                              : "transparent"
                    strokeColor: hotspot.isSel ? view.accent
                                : hotspot.isHover ? view.tint(view.accent, 0.8)
                                : modelData.detached ? view.tint(Kirigami.Theme.textColor, 0.55)
                                : (modelData.view === "side") ? "#0b0c0e" : view.seamColor
                    strokeWidth: hotspot.isSel ? 1.0 : (modelData.detached ? 0.5 : 0.5)
                    strokeStyle: modelData.detached && !hotspot.isSel ? ShapePath.DashLine : ShapePath.SolidLine
                    dashPattern: [2, 1.5]
                    joinStyle: ShapePath.RoundJoin
                    PathSvg { path: modelData.path }
                }

                HoverHandler {
                    id: hover
                    enabled: view.interactive
                    cursorShape: Qt.PointingHandCursor
                }
                TapHandler {
                    enabled: view.interactive
                    onTapped: view.picked(hotspot.modelData.slot)
                }
                QQC2.ToolTip {
                    visible: hotspot.isHover
                    delay: Kirigami.Units.toolTipDelay
                    text: (hotspot.modelData.detached ? "Mode button (underside)" : view.buttonName(hotspot.modelData.slot))
                          + "\n" + view.describe(hotspot.modelData.slot)
                    x: (hotspot.modelData.cx + 4)
                    y: (hotspot.modelData.cy + 4)
                }
            }
        }
        // Labels: +/−, backlit key numbers, "Mode".
        Repeater {
            model: view.part ? view.part.labels : []
            delegate: Text {
                required property var modelData
                readonly property real lit: view.leds.level ? view.leds.level[1] : 0
                x: modelData.x - width / 2
                y: modelData.y - height / 2
                text: modelData.text
                renderType: Text.QtRendering
                font.pixelSize: modelData.kind === "chip" ? 4.2 : (modelData.kind === "key" ? 6.2 : 7)
                font.weight: Font.Bold
                color: modelData.kind === "key"
                       ? (lit > 0.08 ? (view.leds.keys || "#000000") : "#5d636b")
                       : modelData.kind === "chip" ? Kirigami.Theme.textColor : "#aab0b8"
                style: modelData.kind === "key" && lit > 0.08 ? Text.Outline : Text.Normal
                styleColor: "#40000000"
            }
        }
    }
}
