// SPDX-License-Identifier: MPL-2.0
//
// The JSON Rust sends, decoded as far as the app reads it itself (push,
// the icon's number, the share extension's rooms, the theme; the nsh
// screens read every event, `ui/protocol.test.tsx`). The fixtures are
// written by mothrix-ffi's test `what_the_swift_side_decodes`
// (MOTHRIX_WRITE_FIXTURES=1 cargo test -p mothrix-ffi): when a Rust type
// changes, write them again and see whether this still decodes.

import XCTest
@testable import Mothrix

final class DecodingTests: XCTestCase {
    private func fixture(_ name: String) throws -> Data {
        let here = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        return try Data(contentsOf: here.appendingPathComponent("Fixtures/\(name).json"))
    }

    func testTheSnapshotDecodes() throws {
        let event = try JSONDecoder.mothrix.decode(MothrixEvent.self, from: fixture("snapshot"))
        guard case .snapshot(let snapshot) = event else { return XCTFail("\(event)") }
        XCTAssertEqual(snapshot.accounts.count, 2)
        XCTAssertFalse(snapshot.rooms.isEmpty)
        XCTAssertEqual(snapshot.openRoom, "!a")
        XCTAssertEqual(snapshot.settings.theme.name, "mothrix")
        XCTAssertTrue(snapshot.settings.prefs.notifications)
    }

    /// The fixture holds one event of every kind Rust sends (its test does
    /// not compile when a kind is added without a sample): each decodes,
    /// those the app reads as what they are.
    func testEveryEventDecodes() throws {
        let events = try JSONDecoder.mothrix.decode([MothrixEvent].self, from: fixture("events"))
        XCTAssertGreaterThanOrEqual(events.count, 21)
        XCTAssertTrue(events.contains { if case .accounts(let list) = $0 { return !list.isEmpty }; return false })
        XCTAssertTrue(events.contains { if case .rooms(let list) = $0 { return !list.isEmpty }; return false })
        XCTAssertTrue(events.contains { if case .opened(let room, _) = $0 { return room != nil }; return false })
        XCTAssertTrue(events.contains { if case .settings(let settings) = $0 { return settings.theme.name == "mothrix" }; return false })
        XCTAssertTrue(events.contains { if case .other("timeline") = $0 { return true }; return false })
    }
}
