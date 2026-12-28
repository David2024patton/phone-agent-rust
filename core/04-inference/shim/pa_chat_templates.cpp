/* The implementation of the seam declared in
 * pa_chat_templates.h. Built against the pinned llama.cpp
 * common layer; see this folder's README.md for the build. */

#include "pa_chat_templates.h"

#include "chat.h"
#include "llama.h"

#include <cstring>
#include <string>

int pa_chat_templates_support_thinking(const struct llama_model * model) {
    if (model == nullptr) {
        return -1;
    }
    try {
        auto tmpls = common_chat_templates_init(model, "");
        if (!tmpls) {
            return -1;
        }
        return common_chat_templates_support_enable_thinking(tmpls.get()) ? 1 : 0;
    } catch (...) {
        return -1;
    }
}

int pa_chat_templates_apply_thinking(const struct llama_model * model,
                                     const char * system_text,
                                     const char * user_text,
                                     int enable_thinking,
                                     char * out,
                                     int cap) {
    if (model == nullptr) {
        return -1;
    }
    try {
        auto tmpls = common_chat_templates_init(model, "");
        if (!tmpls) {
            return -1;
        }
        common_chat_templates_inputs inputs;
        inputs.use_jinja = true;
        inputs.add_generation_prompt = true;
        inputs.enable_thinking = enable_thinking != 0;
        if (system_text != nullptr && system_text[0] != '\0') {
            common_chat_msg msg;
            msg.role = "system";
            msg.content = system_text;
            inputs.messages.push_back(msg);
        }
        {
            common_chat_msg msg;
            msg.role = "user";
            msg.content = user_text != nullptr ? user_text : "";
            inputs.messages.push_back(msg);
        }
        const auto params = common_chat_templates_apply(tmpls.get(), inputs);
        const std::string prompt = params.prompt.str();
        const int need = static_cast<int>(prompt.size());
        if (out != nullptr && cap > need) {
            std::memcpy(out, prompt.data(), prompt.size());
            out[need] = '\0';
        }
        return need;
    } catch (...) {
        return -1;
    }
}
