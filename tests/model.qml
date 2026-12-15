import QtQuick
import Quickshell
import "ui" as Ceramic

ShellRoot {
  Component.onCompleted: {
    const engine = Ceramic.Engine
    const name = "<img src='file:///none'>"
    const sample = {installed:true, running:true, volume:31, output:name, devices:[name]}
    if (!engine.read(JSON.stringify(sample), true) || engine.devices[0] !== name)
      throw Error("lost a device name")
    if (engine.read("{}", true) || engine.read("unreadable", true))
      throw Error("accepted an invalid snapshot")
    sample.volume = 101
    if (engine.read(JSON.stringify(sample), true) || engine.level !== 31)
      throw Error("invalid volume replaced the last valid one")
    if (label.textFormat !== Text.PlainText || label.text !== name)
      throw Error("device labels must remain plain text")
    console.log("MODEL PASSED")
    Qt.callLater(Qt.quit)
  }
  Ceramic.Label { id: label; text: Ceramic.Engine.output }
}
