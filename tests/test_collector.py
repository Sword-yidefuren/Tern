"""Offline contract tests for the 0.2.4 companion scraper. Pass its file path."""
import contextlib
import io
import json
import runpy
import sys
import tempfile
from datetime import datetime
from pathlib import Path
from unittest.mock import Mock, patch
from urllib.error import HTTPError

listing = '<a href="info/1018/111.htm">Synthetic item A</a>'
detail = '<h1>Synthetic item A</h1><div class="content">Synthetic content</div>'


class Response(io.BytesIO):
    status = 200

    def __init__(self, url, body):
        super().__init__(body.encode())
        self.url = url

    def geturl(self):
        return self.url


def request(req, timeout):
    url = req.full_url
    assert url.startswith("https://nbw.sztu.edu.cn/")
    if "/info/" in url:
        return Response(url, "<title>Service temporarily unavailable</title>" if mode == "partial" and "222.htm" in url else detail)
    if mode == "network":
        raise TimeoutError()
    if mode == "forbidden":
        raise HTTPError(url, 403, "", {}, None)
    if mode == "redirect":
        return Response("https://example.invalid/", listing)
    return Response(url, {
        "login": '<input type="password">' + listing,
        "unknown": "<title>changed</title>",
        "blank": "",
        "partial": listing + listing.replace("111", "222"),
    }.get(mode, listing * 2))


with tempfile.TemporaryDirectory() as directory, patch("urllib.request.urlopen", request):
    module = runpy.run_path(sys.argv[1])
    main = module["main"]
    directory = Path(directory)
    today = datetime.now().strftime("%Y-%m-%d")
    daily = directory / f"gongwentong_daily_{today}.json"
    error = directory / f"gongwentong_error_{today}.json"
    history = directory / "history.json"
    push = Mock(return_value=True)
    main.__globals__.update(OUTPUT_DIR=str(directory), HISTORY_FILE=str(history),
                            push_to_wechat=push, load_push_config=lambda: {})
    def run(expected):
        with contextlib.redirect_stdout(io.StringIO()):
            assert main() is expected

    mode = "network"
    run(False)
    assert not daily.exists() and not history.exists()
    push.assert_not_called()
    mode = "success"
    run(True)
    assert not error.exists()
    assert json.loads(daily.read_bytes())["collection"]["new_count"] == 1
    assert len(json.loads(history.read_bytes())) == 1
    assert push.call_count == 1
    before = {p: p.read_bytes() for p in (daily, daily.with_suffix(".txt"), history)}
    for mode, reason in [
        ("network", "network"), ("forbidden", "access"), ("redirect", "access"),
        ("login", "access"), ("unknown", "parse"), ("blank", "page"), ("partial", "detail")
    ]:
        run(False)
        issue = json.loads(error.read_bytes())
        assert issue["reason"] == reason, issue
        assert set(issue) == {"date", "matched", "processed", "reason", "checked_at"}
        assert all(p.read_bytes() == data for p, data in before.items())
        assert push.call_count == 1
    mode = "success"
    write = module["atomic_write"]

    def storage_full(path, data):
        if path.endswith(".txt"):
            raise OSError()
        write(path, data)

    with patch.dict(main.__globals__, atomic_write=storage_full):
        run(False)
        assert json.loads(error.read_bytes())["reason"] == "storage"
        assert all(p.read_bytes() == data for p, data in before.items())
        assert push.call_count == 1
    history.write_bytes(b"{")
    run(False)
    assert json.loads(error.read_bytes())["reason"] == "history"
    assert push.call_count == 1
    history.write_bytes(before[history])
    run(True)
    assert not error.exists()
    assert push.call_count == 2
    saved = json.loads(daily.read_bytes())
    assert saved["collection"]["new_count"] == 0
    assert saved["collection"]["matched"] == 1
    assert saved["articles"][0]["is_new"] is False
    assert not list(directory.glob("*.tmp"))
    print("PASS offline collector, recovery, duplicate links, history and push checks")
