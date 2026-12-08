# Re-record docs/demo/<app>.gif (app: jh, ability or chuop). Needs agg and
# assets/fonts/D2Coding*.ttf, both local only.
demo-gif app:
    cargo build --release -p {{app}}
    /usr/bin/python3 scripts/record-demo.py {{app}}
