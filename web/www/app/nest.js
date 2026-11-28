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
    "){1,13}|not sure|Unknown from the name[.])$" };
});

function messages(op, name, context) {
  var question = op === "GUESS" ?
    "Explain this computer process to a non-technical person. WHAT: what it is. WHY: why it uses CPU or battery. " +
    "STOP: what happens if you stop it, and is it safe. Exactly three fields, at most 20 words each. " +
    "If unsure, say 'not sure' on that line. Do not invent." :
    "You are Dio, the task viewer's local assistant. Explain this process and its cost in two short sentences. Use the supplied context.";
  var subject = JSON.stringify({ process: name, context: context });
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
      var power = navigator.getBattery ? withTimeout(navigator.getBattery(), 1200).then(function (battery) {
        return typeof battery.level === "number" ? String(Math.round(battery.level * 100)) : "-";
      }).catch(function () { return "-"; }) : Promise.resolve("-");
      power.then(function (battery) {
        var now = new Date();
        var seconds = now.getHours()*3600 + now.getMinutes()*60 + now.getSeconds();
        corvus.nest_receive("NEST_ENV " + id + "\n" + seconds + " " + battery);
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
