/// The target block every row-addressed command sends, built in one place.
///
/// The host resolves a target by the NUMERIC row id and refuses anything else
/// before the engine sees the command (`target.rowId` must be a u64:
/// reev-protocol/src/command.rs, and the refusal surfaces as
/// proto.invalidPayload). The projection keys rows by the string form of that
/// id, so the conversion belongs here, once, instead of in each command that
/// addresses a row.
///
/// It lives beside the transport that sends commands rather than in the app,
/// because the rule is about every command that addresses a row and the app is
/// only one of the packages that sends them. The guard that enforces it
/// (app/test/row_target_is_built_once_test.dart) scans the app's `lib` and every
/// package's `lib` for this definition and for hand-built targets, so a package
/// that copies the map is caught the way the app's copy was.
Map<String, dynamic> rowTarget(int rowId, String entityId) =>
    {'rowId': rowId, 'entityId': entityId};
