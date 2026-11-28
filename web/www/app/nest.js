// All task data stays in this tab or goes to the user's loopback Ollama.
import { hasWebGPU, webLLM, withTimeout } from "./dio.js";

var model = "SmolLM2-135M-Instruct-q0f16-MLC";
var engine = null;
var fields = ["WHAT", "WHY", "STOP"];
var word = "[A-Za-z0-9][A-Za-z0-9'/-]{0,22}[,.]?";
var stems = { WHAT: "It may", WHY: "It may spend CPU time", STOP: "Stopping it could" };
var schema = { type: "object", properties: {}, required: fields, additionalProperties: false };
fields.forEach(function (key) {
  schema.properties[key] = { type: "string", pattern: "^(" + stems[key] + "( " + word +
    "){1,13}|Unknown from the name[.])$" };
});

function messages(op, name, context) {
  var question = op === "GUESS" ?
    "Describe a computer process from its name. WHAT is its likely purpose? WHY might it use CPU or battery? " +
    "STOP describes what could happen if it exits. Use one short sentence per field, at most 20 words. Say when uncertain." :
    "You are Dio, the task viewer's local assistant. Explain this process and its cost in two short sentences. Use the supplied context.";
  var subject = op === "GUESS" ? "Process name: " + JSON.stringify(name) +
    ". WHAT describes its purpose, WHY describes processing work, STOP describes the likely effect of termination." :
    JSON.stringify({ process: name, context: context });
  return [{ role: "system", content: question }, { role: "user", content: subject }];
}

function plain(text) {
  return text.normalize("NFKD").replace(/[^\x20-\x7e\s]/g, "").trim().replace(/\s+/g, " ");
}

function panel(op, text) {
  if (op === "MORE") {
    var more = plain(text).slice(0, 600);
    if (!more) throw new Error("empty answer");
    return more;
  }
  var obj = JSON.parse(text);
  if (!obj || Object.keys(obj).length !== 3) throw new Error("invalid field count");
  return fields.map(function (label) {
    var line = plain(obj[label]);
    if (!line || line.length > 192 || line.split(" ").length > 20) throw new Error("invalid field");
    return label + ": " + line;
  }).join("\n");
}

function browserAnswer(op, chat, progress) {
  return hasWebGPU().then(function (available) {
    if (!available) throw new Error("no WebGPU");
    if (!engine) {
      engine = webLLM().then(function (runtime) {
        return runtime.CreateMLCEngine(model, { initProgressCallback: progress });
      }).catch(function (error) { engine = null; throw error; });
    }
    return engine;
  }).then(function (loaded) {
    var options = { messages: chat, temperature: 0, max_tokens: 256 };
    if (op === "GUESS") options.response_format = { type: "json_object", schema: JSON.stringify(schema) };
    return loaded.chat.completions.create(options);
  }).then(function (result) { return panel(op, result.choices[0].message.content); });
}

function ollamaAnswer(op, chat) {
  var body = { model: "gemma3:270m", stream: false, messages: chat, options: { temperature: 0, num_predict: 256 } };
  if (op === "GUESS") body.format = schema;
  return fetch("http://127.0.0.1:11434/api/chat", { method: "POST", redirect: "error",
    headers: { "Content-Type": "application/json" }, body: JSON.stringify(body) }).then(function (res) {
    if (!res.ok) throw new Error("Ollama unavailable");
    return res.json();
  }).then(function (result) { return panel(op, result.message.content); });
}

export function connectNest(corvus, status) {
  var snapshot = "", queue = Promise.resolve();
  var file = document.getElementById("nest-file");
  file.addEventListener("change", function () {
    var selected = file.files[0];
    file.value = "";
    if (!selected) return;
    if (selected.size > 2048) { status("Snapshot exceeds 2048 bytes"); return; }
    var reader = new FileReader();
    reader.onload = function () {
      if (corvus.nest_import(reader.result)) { snapshot = reader.result; status("Host snapshot loaded"); }
      else status("Open the Nest list and choose a --nest-snapshot file");
      document.getElementById("input").focus();
    };
    reader.onerror = function () { status("Could not read snapshot"); };
    reader.readAsText(selected);
  });

  window.corvusNestRequest = function (op, id, name, context) {
    // Return to wasm before delivering a response. Serialize access to the GPU engine.
    if (op === "LIST" || op === "ENV") {
      Promise.resolve().then(function () {
        var now = new Date();
        var seconds = now.getHours()*3600 + now.getMinutes()*60 + now.getSeconds();
        corvus.nest_receive("NEST_ENV " + id + "\n" + seconds + " -");
        if (op === "LIST") corvus.nest_receive("NEST_LIST " + id + "\n" + snapshot);
      });
      return;
    }
    queue = queue.then(function () {
      if (!corvus.nest_pending(id)) return;
      var chat = messages(op, name, context);
      function progress(report) {
        if (corvus.nest_pending(id)) status("Loading local Nest model " + Math.floor(report.progress * 100) + "%");
      }
      return withTimeout(browserAnswer(op, chat, progress), 240000).catch(function () {
        if (!corvus.nest_pending(id)) return "";
        return withTimeout(ollamaAnswer(op, chat), 35000);
      }).catch(function () { return ""; }).then(function (reply) {
        if (corvus.nest_pending(id)) {
          corvus.nest_receive("NEST_" + op + " " + id + "\n" + reply);
          status("running");
        }
      });
    });
  };
}
