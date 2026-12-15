# ENDGOAL

An Android app, built in Rust, that gives David a working agent in
his pocket:

- The brain runs on the phone itself (a local GGUF model by default),
  so it works with no signal and no cloud bill.
- The hands work the phone's own apps through accessibility and a
  virtual display, one verified action at a time.
- The approvals system fences everything: banking, authenticator,
  and crypto apps are hard blocked with no override, and anything
  that sends, buys, or deletes asks first.
- Models are downloaded and swapped inside the app, sized to the
  device by a fit estimator fed from checked hardware data.
- Voice in and out, because David dictates.

Done means: the app on David's phone passes his real daily use, the
gates are green, and every claim in the docs has a check behind it.
