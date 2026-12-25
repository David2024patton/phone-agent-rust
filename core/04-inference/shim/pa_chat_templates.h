/* pa_chat_templates: the C seam over llama.cpp's common chat
 * template layer (NG10 R3b, release 0.36.24).
 *
 * The pinned llama.cpp keeps thinking control in its C++ common
 * layer: common_chat_templates_apply takes an enable_thinking
 * input and renders the model's jinja template with it, and
 * common_chat_templates_support_enable_thinking reports whether
 * a model's template declares the variable. Neither has a C API.
 * The original AndroidHarness reached the same functions from
 * its own C++ bridge (app/src/main/cpp/local_chat.cpp, which
 * links LLAMA_BUILD_COMMON). This shim is the same move in our
 * shape: two small extern "C" functions the Rust sys layer can
 * bind, and nothing else. It holds no state; each call inits the
 * templates for the model, renders, and frees them.
 */
#ifndef PA_CHAT_TEMPLATES_H
#define PA_CHAT_TEMPLATES_H

struct llama_model;

#ifdef __cplusplus
extern "C" {
#endif

/* 1 when the model's chat template declares enable_thinking
 * support, 0 when it does not, -1 when the templates cannot be
 * built for the model at all. */
int pa_chat_templates_support_thinking(const struct llama_model * model);

/* Renders the system and user messages through the model's
 * jinja chat template with the generation prompt on and
 * enable_thinking set as given. Follows the
 * llama_chat_apply_template buffer contract: returns the prompt
 * length in bytes excluding the NUL, or -1 on failure. When
 * out is NULL or cap is not larger than the length, nothing is
 * written and the caller retries with a bigger buffer. */
int pa_chat_templates_apply_thinking(const struct llama_model * model,
                                     const char * system_text,
                                     const char * user_text,
                                     int enable_thinking,
                                     char * out,
                                     int cap);

#ifdef __cplusplus
}
#endif

#endif
