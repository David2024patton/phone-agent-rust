/* Critic rule engine, native C ABI (spec docs/RULE-ENGINE-SPEC.md
 * section 2.5, TODO T-I.20). The snap-on SDK surface of
 * libcritic_engine.so / libcritic_engine.a: two functions, one
 * eval contract, the exact same EvalRequest JSON in and
 * EngineResult JSON out as the critic_engine.wasm build.
 *
 * The library keeps no state between calls and reaches
 * nothing outside the buffers it is handed: no filesystem,
 * no network, no environment. A malformed request yields a
 * result whose "error" field is set, never a crash and never
 * a null buffer, so the host can always read why.
 */
#ifndef CRITIC_ENGINE_H
#define CRITIC_ENGINE_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Evaluates one eval request JSON document.
 *
 * input_ptr/input_len: the request bytes (input_ptr may be
 * NULL only when input_len is 0). out_len must point to
 * writable memory; on return it holds the result length.
 * The returned buffer is owned by the caller and must be
 * returned through critic_free_output with the same length.
 * Returns NULL only when out_len is NULL, because then the
 * result length has nowhere to go. */
uint8_t *critic_eval_rules(const uint8_t *input_ptr, size_t input_len,
                           size_t *out_len);

/* Returns a buffer handed out by critic_eval_rules. The
 * pointer and length must be exactly the pair that call
 * returned, and the buffer must not be used afterwards.
 * A NULL pointer or a zero length is a no-op. */
void critic_free_output(uint8_t *ptr, size_t len);

#ifdef __cplusplus
}
#endif

#endif /* CRITIC_ENGINE_H */
