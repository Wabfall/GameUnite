// What a hand does on a program's window, through macOS's accessibility:
//   swift scripts/macos-press.swift <pid> list
//   swift scripts/macos-press.swift <pid> press <label>
// It prints the elements that have a label, or presses the first button that has this one.
import ApplicationServices
import Foundation

let args = CommandLine.arguments
guard args.count > 2, let pid = pid_t(args[1]) else { print("macos-press <pid> list | press <label>"); exit(2) }
let program = AXUIElementCreateApplication(pid)

func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
  var value: AnyObject?
  return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func label(_ element: AXUIElement) -> String {
  [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute]
    .compactMap { attribute(element, $0) as? String }.filter { !$0.isEmpty }.joined(separator: " / ")
}

/// Goes through the elements, parents first, until `stop` says so.
var left = 8000
func walk(_ element: AXUIElement, _ depth: Int, _ stop: (AXUIElement, String, String, Int) -> Bool) -> Bool {
  left -= 1
  if left < 0 || depth > 80 { return false }
  if stop(element, attribute(element, kAXRoleAttribute) as? String ?? "?", label(element), depth) { return true }
  for child in (attribute(element, kAXChildrenAttribute) as? [AXUIElement]) ?? [] where walk(child, depth + 1, stop) {
    return true
  }
  return false
}

if args[2] == "press", args.count > 3 {
  let wanted = args[3]
  let done = walk(program, 0) { element, role, text, _ in
    guard role == kAXButtonRole as String || role == "AXLink",
      text == wanted || text.hasPrefix(wanted + " ") || text.hasPrefix(wanted + "\n")
    else { return false }
    return AXUIElementPerformAction(element, kAXPressAction as CFString) == .success
  }
  exit(done ? 0 : 1)
}
_ = walk(program, 0) { _, role, text, depth in
  if !text.isEmpty { print(String(repeating: " ", count: min(depth, 20)) + role + " " + text.prefix(160)) }
  return false
}
