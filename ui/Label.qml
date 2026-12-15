import QtQuick
import qs.Commons
import qs.Commons as Commons

Text {
  id: root
  readonly property var typeface: Style.font
  readonly property var popupColors: Commons.Color.popups
  textFormat: Text.PlainText
  font.family: root.typeface.family
  font.pixelSize: root.typeface.body
  color: root.popupColors.text
  elide: Text.ElideRight
}
