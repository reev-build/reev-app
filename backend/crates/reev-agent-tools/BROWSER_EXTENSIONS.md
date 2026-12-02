# Browser bridge extensions (delta 28)

Facade members (all capability-gated; a backend that does not advertise the tab capability never exposes them):

| Capability id | Tab members | Broker commands |
|---|---|---|
| network | tab.network.enable/disable/events | networkEnable, networkDisable, getNetworkEvents (wire filter key `httpMethod`, not `method`) |
| blocking | tab.blocking.set/usePreset/get/clear/presets | setBlockList, getBlockList, clearBlockList (blockedCount also in getState state) |
| console | tab.console.logs/errors/clear | getConsoleLogs, getPageErrors, clearConsoleLogs |
| cookies | tab.cookies.get/set/clear | getCookies, setCookie, clearCookies |
| storage | tab.storage.get/set/remove/clear | getStorage, setStorageItem, removeStorageItem, clearStorage |
| cookies+storage | tab.exportSession/importSession | exportSession, importSession |
| emulation | tab.emulation.setUserAgent/setDeviceMetrics/setTouch, tab.applyDevicePreset/listDevicePresets, open() device options | setUserAgent{userAgent|reset}, setDeviceMetrics{w,h,dpr,mobile,touch|reset}, setTouchEmulation |
| throttle | tab.setNetworkThrottle/networkThrottle | setNetworkThrottle{preset,offline,latencyMs,downKbps,upKbps}, getNetworkThrottle |

Presets: throttle offline | slow-3g (2000ms, 400/400 kbps) | fast-3g (562ms, 1600/750) | 4g (170ms, 9000/9000) | none.
Devices: iphone-se, iphone-15, pixel-8, galaxy-s23, ipad-mini, ipad-pro-11, laptop-1366, desktop-1920, desktop-2560.
Rings: network 500, console 1000, page errors 1000. bodyMaxBytes default 262144, max 1048576.
Manifest version 11. Tests: jsrepl::browser::tests::ext_*, browser::tests::delta28_*.
