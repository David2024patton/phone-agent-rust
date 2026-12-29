// Critic engine browser host (TODO T-I.15, spec v3 universal
// wasm execution).
//
// This file is the third host of the one engine artifact. The
// server runs critic_engine.wasm in wazero, the critic-engine
// CLI runs it in wazero, and the browser runs the exact same
// bytes here, through the spec 2.5 ABI by hand: alloc, write
// the request JSON, call eval_rules, read the packed
// (ptr << 32) | len result, dealloc both buffers. The module
// declares zero imports, so instantiation needs no host
// capabilities at all: no filesystem, no network, nothing.
// There is no second engine implementation in this file; it
// only moves bytes in and out of the module.
//
// The wasm is staged beside the built app at
// engine/critic_engine.wasm by scripts/stage-engine-web.sh
// after `flutter build web`.
//
// Browser surface (used by the Flutter pre-scan tab through
// dart:js_interop):
//
//   window.CriticEngineHost.evalRequest(requestJsonString)
//     -> Promise<string>  the engine's raw result JSON
//   window.CriticEngineHost.seedRules()
//     -> Promise<string>  the module's seed pack JSON array
//
// Node surface (used by the three host parity test, and handy
// for debugging): requiring this file exports createHost and
// evalRequestWith; running it directly evaluates a request:
//
//   node engine_host.js <critic_engine.wasm> <request.json>
//   node engine_host.js <critic_engine.wasm> --seed-rules

(function (global) {
  'use strict';

  var DEFAULT_WASM_URL = 'engine/critic_engine.wasm';

  function unpack(packed) {
    return {
      ptr: Number(packed >> 32n),
      len: Number(packed & 0xffffffffn),
    };
  }

  // createHost takes the wasm bytes and returns the two ABI
  // calls. One instance is reused; calls are serialized
  // through a promise chain because the module's allocator
  // state is per instance and two interleaved round trips
  // could otherwise cross their buffers.
  function createHost(wasmBytes) {
    var instancePromise = WebAssembly.instantiate(wasmBytes, {}).then(
      function (result) {
        return result.instance;
      }
    );
    var chain = Promise.resolve();

    function roundTrip(fnName, inputBytes) {
      var run = chain.then(function () {
        return instancePromise.then(function (instance) {
          var exports = instance.exports;
          var memory = exports.memory;
          if (!exports.alloc || !exports.dealloc || !exports[fnName]) {
            throw new Error(
              'critic engine wasm is missing an ABI export (alloc, dealloc, ' +
                fnName +
                ')'
            );
          }
          var inPtr = 0;
          var inLen = 0;
          if (inputBytes) {
            inLen = inputBytes.length;
            inPtr = exports.alloc(inLen);
            // A fresh view after alloc: growing memory
            // detaches the previous ArrayBuffer.
            new Uint8Array(memory.buffer).set(inputBytes, inPtr);
          }
          try {
            var packed =
              fnName === 'seed_rules'
                ? exports[fnName]()
                : exports[fnName](inPtr, inLen);
            var out = unpack(BigInt(packed));
            var bytes = new Uint8Array(memory.buffer).slice(
              out.ptr,
              out.ptr + out.len
            );
            exports.dealloc(out.ptr, out.len);
            return bytes;
          } finally {
            if (inputBytes) {
              exports.dealloc(inPtr, inLen);
            }
          }
        });
      });
      chain = run.then(
        function () {},
        function () {}
      );
      return run;
    }

    var encoder = new TextEncoder();
    var decoder = new TextDecoder();

    return {
      evalRequest: function (requestJson) {
        return roundTrip('eval_rules', encoder.encode(requestJson)).then(
          function (bytes) {
            return decoder.decode(bytes);
          }
        );
      },
      seedRules: function () {
        return roundTrip('seed_rules', null).then(function (bytes) {
          return decoder.decode(bytes);
        });
      },
    };
  }

  // evalRequestWith is the one-shot form the node CLI mode
  // and the parity test use.
  function evalRequestWith(wasmBytes, requestJson) {
    return createHost(wasmBytes).evalRequest(requestJson);
  }

  function seedRulesWith(wasmBytes) {
    return createHost(wasmBytes).seedRules();
  }

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = {
      createHost: createHost,
      evalRequestWith: evalRequestWith,
      seedRulesWith: seedRulesWith,
    };
    if (typeof require !== 'undefined' && require.main === module) {
      var fs = require('fs');
      var wasmBytes = fs.readFileSync(process.argv[2]);
      var mode = process.argv[3];
      var finish = function (text) {
        process.stdout.write(text + '\n');
      };
      if (mode === '--seed-rules') {
        seedRulesWith(wasmBytes).then(finish, function (err) {
          console.error(err);
          process.exit(2);
        });
      } else {
        var requestJson = fs.readFileSync(mode, 'utf8');
        evalRequestWith(wasmBytes, requestJson).then(finish, function (err) {
          console.error(err);
          process.exit(2);
        });
      }
    }
    return;
  }

  // Browser: lazy singleton host. The wasm fetch waits for
  // the first call so the app shell never pays the engine's
  // download until a pre-scan actually runs.
  var browserHostPromise = null;
  function browserHost() {
    if (!browserHostPromise) {
      var url = new URL(DEFAULT_WASM_URL, document.baseURI);
      browserHostPromise = fetch(url)
        .then(function (res) {
          if (!res.ok) {
            throw new Error(
              'critic engine wasm not served at ' +
                url +
                ' (HTTP ' +
                res.status +
                '); was scripts/stage-engine-web.sh run after the web build?'
            );
          }
          return res.arrayBuffer();
        })
        .then(function (bytes) {
          return createHost(bytes);
        });
    }
    return browserHostPromise;
  }

  global.CriticEngineHost = {
    evalRequest: function (requestJson) {
      return browserHost().then(function (host) {
        return host.evalRequest(requestJson);
      });
    },
    seedRules: function () {
      return browserHost().then(function (host) {
        return host.seedRules();
      });
    },
  };
})(typeof window !== 'undefined' ? window : globalThis);
