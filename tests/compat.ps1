# Run selected upstream cases as page scripts in a disposable AppContainer.
$ErrorActionPreference = 'Stop'
$promise = 'https://raw.githubusercontent.com/tc39/test262/e4a5a93b463b02653ce963c58c9fabbfaec528d3/test/built-ins/Promise/prototype/then'
$events = 'https://raw.githubusercontent.com/web-platform-tests/wpt/17145bca20ef4c58e777310fc6eb21bc7c306617/dom/events'
$cases = [ordered]@{
    "$promise/S25.4.5.3_A4.1_T1.js" = 1
    "$promise/S25.4.5.3_A4.1_T2.js" = 1
    "$promise/S25.4.5.3_A4.2_T1.js" = 1
    "$promise/S25.4.5.3_A4.2_T2.js" = 1
    "$events/EventTarget-add-remove-listener.any.js" = 1
    "$events/AddEventListenerOptions-once.any.js" = 4
    "$events/EventTarget-removeEventListener.any.js" = 1
}
$failed = @()
$oldSource = $env:OTHERWISE_TEST_JS
$oldCount = $env:OTHERWISE_EXPECT_COUNT
try {
    foreach ($url in $cases.Keys) {
        $env:OTHERWISE_TEST_JS = (Invoke-WebRequest -Uri $url -TimeoutSec 20).Content
        $env:OTHERWISE_EXPECT_COUNT = $cases[$url]
        cargo test --locked -q -p otherwise --test local upstream -- --ignored --exact
        if ($LASTEXITCODE) { $failed += $url } else { Write-Output "PASS $url" }
    }
} finally {
    $env:OTHERWISE_TEST_JS = $oldSource
    $env:OTHERWISE_EXPECT_COUNT = $oldCount
}
if ($failed.Count) { throw "Failed upstream cases $failed" }
