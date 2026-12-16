pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import Quickshell.Io
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "ui" as Ceramic

BarWidget {
  id: root
  readonly property var typeface: Style.font
  readonly property var popupColors: Commons.Color.popups
  readonly property var layoutSpacing: Style.spacing
  moduleName: "io.github.parkerrdev.ceramickeys"
  implicitWidth: button.implicitWidth
  implicitHeight: button.implicitHeight
  property bool sampleFailed: false
  property bool popupOpen: false
  readonly property bool ready: Ceramic.Engine.mode === "ready"
  readonly property color ink: root.popupColors.text
  readonly property string setup: decodeURIComponent(String(Qt.resolvedUrl("setup")).replace(/^file:\/\//, ""))
  readonly property string selection: {
    const name = Ceramic.Engine.output
    if (!name || Ceramic.Engine.devices.includes(name)) return name
    return Ceramic.Engine.devices.find(device => device.toLowerCase().includes(name.toLowerCase())) || name
  }

  function close() { popupOpen = false }
  function toggle() { Ceramic.Engine.write(["toggle"]) }
  onPopupOpenChanged: if (popupOpen) {
    sampleFailed = false
    preview.failed = false
    Ceramic.Engine.failed = false
    Ceramic.Engine.refresh(true)
  }

  Commons.Translations { id: strings; directory: Qt.resolvedUrl("i18n") }

  Ceramic.Preview { id: preview }
  Ceramic.TypingPad { id: pad; sound: preview; catalog: strings }

  BarIconButton {
    id: button
    anchors.fill: parent
    bar: root.bar
    text: !root.ready || Ceramic.Engine.playing ? "󰌌" : "󰌐"
    tooltipText: !root.ready ? strings.t("title") : Ceramic.Engine.playing
      ? strings.t("on").arg(Commons.I18n.formatNumber(Ceramic.Engine.level)) : strings.t("off")
    Accessible.role: Accessible.Button
    Accessible.name: tooltipText
    Accessible.onPressAction: root.popupOpen = !root.popupOpen
    onPressed: function(mouseButton) {
      if (mouseButton === Qt.RightButton && root.ready) root.toggle()
      else root.popupOpen = !root.popupOpen
    }
    onWheelMoved: function(delta) {
      if (root.ready && delta !== 0) Ceramic.Engine.setVolume(Ceramic.Engine.level + (delta > 0 ? 2 : -2))
    }
  }

  PopupCard {
    id: popup
    anchorItem: root
    bar: root.bar
    owner: root
    open: root.popupOpen
    contentWidth: fittedContentWidth(Style.space(344))
    contentHeight: fittedContentHeight(body.implicitHeight)

    Column {
      id: body
      width: parent.width
      spacing: Style.space(10)

      RowLayout {
        width: parent.width
        Ceramic.Label {
          Layout.fillWidth: true
          text: strings.t("title")
          font.pixelSize: root.typeface.subtitle
          font.bold: true
        }
        ToggleSwitch {
          visible: root.ready
          checked: Ceramic.Engine.playing
          foreground: root.ink
          busy: Ceramic.Engine.busy
          activeFocusOnTab: true
          Accessible.role: Accessible.CheckBox
          Accessible.name: strings.t("toggle")
          Accessible.checked: checked
          Accessible.onPressAction: root.toggle()
          Keys.onSpacePressed: root.toggle()
          onToggled: root.toggle()
        }
      }

      Ceramic.Label {
        width: parent.width
        wrapMode: Text.Wrap
        font.pixelSize: root.typeface.caption
        opacity: 0.8
        text: strings.t("credit")
      }

      Column {
        width: parent.width
        spacing: Style.space(6)
        visible: Ceramic.Engine.mode === "setup" || (root.ready && Ceramic.Engine.canPreview)
        Ceramic.Label {
          width: parent.width
          text: strings.t(preview.busy ? "loading" : "listen")
        }
        RowLayout {
          width: parent.width
          spacing: Style.space(6)
          Repeater {
            model: ["key", "space", "enter"]
            Button {
              id: sample
              required property string modelData
              Layout.fillWidth: true
              Layout.preferredWidth: Style.space(modelData === "space" ? 140 : modelData === "enter" ? 94 : 58)
              Layout.preferredHeight: Style.space(40)
              text: modelData === "key" ? "A" : modelData === "space" ? "Space" : "Enter"
              background: Qt.alpha(root.ink, 0.08)
              foreground: root.ink
              focusable: true
              Accessible.role: Accessible.Button
              Accessible.name: text
              Accessible.onPressAction: clicked()
              onClicked: {
                root.sampleFailed = false
                if (!root.ready) {
                  preview.prepare(modelData)
                  return
                }
                const next = voices.find(v => !v.running)
                if (!next) return
                next.command = Ceramic.Engine.cli.concat(["preview", modelData])
                next.running = true
              }
              // Keep the number of simultaneous previews bounded during fast clicks.
              property list<Process> voices: [
                Voice {}, Voice {}, Voice {}
              ]
              component Voice: Process {
                onExited: function(code) { if (code !== 0) root.sampleFailed = true }
              }
            }
          }
        }
        Button {
          width: parent.width
          visible: !root.ready
          focusable: true
          text: strings.t("type")
          onClicked: {
            root.close()
            pad.open()
          }
        }
        Ceramic.Label {
          width: parent.width
          visible: root.sampleFailed || preview.failed
          wrapMode: Text.Wrap
          text: strings.t("previewError")
        }
      }

      Ceramic.Label {
        width: parent.width
        visible: text !== ""
        wrapMode: Text.Wrap
        text: Ceramic.Engine.mode === "setup" ? strings.t("explain")
          : Ceramic.Engine.mode === "error" ? strings.t("readError")
          : Ceramic.Engine.failed ? strings.t("writeError") : ""
      }
      Button {
        width: parent.width
        visible: Ceramic.Engine.mode === "error" || Ceramic.Engine.mode === "setup"
        focusable: true
        bordered: true
        text: Ceramic.Engine.mode === "error" ? strings.t("retry") : strings.t("setup")
        onClicked: {
          if (Ceramic.Engine.mode === "error") Ceramic.Engine.refresh(true)
          else {
            root.close()
            Util.execArgv(["omarchy-launch-tui", "--title=Ceramic Keys", root.setup])
          }
        }
      }

      Column {
        visible: root.ready
        width: parent.width
        spacing: Style.space(4)
        RowLayout {
          width: parent.width
          Ceramic.Label { Layout.fillWidth: true; text: strings.t("volume") }
          Ceramic.Label { text: Commons.I18n.formatNumber(slider.liveValue) + "%" }
        }
        PanelSlider {
          id: slider
          width: parent.width
          value: Ceramic.Engine.level
          minimum: 0
          maximum: 100
          step: 2
          integer: true
          fillColor: root.ink
          knobColor: root.ink
          trackColor: Qt.alpha(root.ink, 0.22)
          activeFocusOnTab: true
          Accessible.role: Accessible.Slider
          Accessible.name: strings.t("volume")
          Accessible.onIncreaseAction: Ceramic.Engine.setVolume(value + step)
          Accessible.onDecreaseAction: Ceramic.Engine.setVolume(value - step)
          Keys.onLeftPressed: Ceramic.Engine.setVolume(value + (mirrored ? step : -step))
          Keys.onRightPressed: Ceramic.Engine.setVolume(value + (mirrored ? -step : step))
          onReleased: function(level) { Ceramic.Engine.setVolume(level) }
        }
      }

      PanelSeparator { visible: root.ready; foreground: root.ink }
      Column {
        visible: root.ready
        width: parent.width
        spacing: Style.space(4)
        RowLayout {
          width: parent.width
          Ceramic.Label { Layout.fillWidth: true; text: strings.t("output"); font.bold: true }
          PanelActionButton {
            iconText: "󰑐"
            foreground: root.ink
            tooltipText: strings.t("refresh")
            focusable: true
            enabled: !Ceramic.Engine.reading
            Accessible.name: tooltipText
            onClicked: Ceramic.Engine.refresh(true)
          }
        }
        ListView {
          id: list
          width: parent.width
          height: Math.min(count, 5) * root.layoutSpacing.popupRowHeight
          clip: true
          boundsBehavior: Flickable.StopAtBounds
          model: [""].concat(Ceramic.Engine.devices)
          delegate: Rectangle {
            id: choice
            required property string modelData
            readonly property bool chosen: modelData === root.selection
            width: list.width
            height: root.layoutSpacing.popupRowHeight
            radius: Style.cornerRadius
            color: pointer.containsMouse || activeFocus ? Style.hoverFill : "transparent"
            activeFocusOnTab: true
            Accessible.role: Accessible.RadioButton
            Accessible.name: label.text
            Accessible.checked: chosen
            Accessible.onPressAction: pick()
            function pick() { Ceramic.Engine.write(["output", modelData || "default"]) }
            Keys.onReturnPressed: pick()
            Keys.onSpacePressed: pick()
            RowLayout {
              anchors.fill: parent
              anchors.leftMargin: Style.space(6)
              anchors.rightMargin: Style.space(6)
              Ceramic.Label {
                id: label
                Layout.fillWidth: true
                text: choice.modelData || strings.t("default")
              }
              Ceramic.Label { text: "✓"; opacity: choice.chosen ? 1 : 0; font.bold: true }
            }
            MouseArea {
              id: pointer
              anchors.fill: parent
              hoverEnabled: true
              cursorShape: Qt.PointingHandCursor
              onClicked: choice.pick()
            }
          }
        }
        Ceramic.Label {
          width: parent.width
          visible: text !== ""
          wrapMode: Text.Wrap
          font.pixelSize: root.typeface.caption
          text: Ceramic.Engine.reading ? "" : !Ceramic.Engine.listed ? strings.t("noOutputs")
            : root.selection && !Ceramic.Engine.devices.includes(root.selection) ? strings.t("missing") : ""
        }
      }
    }
  }
}
