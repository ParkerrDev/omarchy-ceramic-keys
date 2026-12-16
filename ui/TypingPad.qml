pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell
import qs.Commons
import qs.Commons as Commons
import qs.Ui

FloatingWindow {
  id: pad
  required property Preview sound
  required property var catalog
  readonly property var paletteColors: Commons.Color.popups
  readonly property color ink: paletteColors.text
  readonly property var fonts: Style.font
  title: catalog.t("title")
  color: paletteColors.background
  implicitWidth: Style.space(414)
  implicitHeight: Style.space(194)
  minimumSize: Qt.size(Style.space(360), Style.space(194))
  maximumSize: Qt.size(Style.space(540), Style.space(298))
  visible: false

  function open() {
    sound.prepare()
    visible = true
    surface.forceActiveFocus()
  }

  FocusScope {
    id: surface
    anchors.fill: parent
    focus: true
    property string pressed: ""
    // Only handle input delivered to this focused window. Keep no typed text.
    Keys.onPressed: event => {
      if (!pad.visible || !surface.activeFocus) return
      if (event.key === Qt.Key_Escape) { event.accepted = true; pad.visible = false; return }
      if (event.isAutoRepeat || event.modifiers & (Qt.ControlModifier | Qt.AltModifier | Qt.MetaModifier)) return
      let group = ""
      switch (event.key) {
      case Qt.Key_Space: group = "space"; break
      case Qt.Key_Return: case Qt.Key_Enter: case Qt.Key_Backspace: case Qt.Key_Shift: group = "enter"; break
      default: if (event.key >= Qt.Key_Exclam && event.key <= Qt.Key_ydiaeresis) group = "key"
      }
      if (group) {
        event.accepted = true
        surface.tap(group)
      }
    }
    function tap(group) {
      if (!pad.visible || !pad.sound.groups) return
      pressed = group
      release.restart()
      pad.sound.play(group)
    }
    Timer { id: release; interval: 95; onTriggered: surface.pressed = "" }
    ColumnLayout {
      anchors.centerIn: parent
      width: Math.max(0, Math.min(parent.width - Style.space(40), Style.space(468)))
      spacing: Style.space(9)
      RowLayout {
        Layout.fillWidth: true
        Label {
          text: pad.catalog.t("title")
          font.pixelSize: pad.fonts.subtitle
          font.bold: true
          Layout.fillWidth: true
        }
        Label { text: "18%"; opacity: 0.75 }
        PanelActionButton {
          foreground: pad.ink
          iconText: "󰅖"
          tooltipText: "Esc"
          Accessible.name: pad.catalog.t("close")
          onClicked: pad.visible = false
        }
      }
      Label {
        Layout.fillWidth: true
        wrapMode: Text.Wrap
        text: pad.catalog.t(pad.sound.failed ? "previewError" : pad.sound.busy ? "loading" : "typeHint")
      }
      RowLayout {
        Layout.fillWidth: true
        spacing: Style.space(8)
        Repeater {
          model: ["key", "space", "enter"]
          Button {
            required property string modelData
            Layout.fillWidth: true
            Layout.preferredWidth: Style.space(modelData === "space" ? 140 : modelData === "enter" ? 94 : 58)
            Layout.preferredHeight: Style.space(48)
            text: modelData === "key" ? "A" : modelData === "space" ? "Space" : "Enter"
            background: Qt.alpha(pad.ink, surface.pressed === modelData ? 0.26 : 0.08)
            foreground: pad.ink
            enabled: !!pad.sound.groups
            Accessible.role: Accessible.Button
            Accessible.name: text
            Accessible.onPressAction: clicked()
            onClicked: surface.tap(modelData)
          }
        }
      }
      Label {
        Layout.fillWidth: true
        font.pixelSize: pad.fonts.caption
        text: pad.catalog.t("credit")
        opacity: 0.8
      }
    }
  }
}
