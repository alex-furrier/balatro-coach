local M = {}

local REQ_CHAN, RES_CHAN = "bcoach_native_req", "bcoach_native_res"
local available, thread, req_chan, res_chan, last_sent = false, nil, nil, nil, nil

local function trim_slash(p) return type(p) == "string" and (p:gsub("[/\\]+$", "")) or "" end

local function file_exists(path)
  if type(path) ~= "string" or #path == 0 then return false end
  local f = io.open(path, "rb")
  if f then f:close(); return true end
  return false
end

local function read_file(path)
  local f = io.open(path, "rb")
  if not f then return nil end
  local data = f:read("*a"); f:close(); return data
end

local function detect_os()
  if love and love.system and type(love.system.getOS) == "function" then
    local ok, os_name = pcall(love.system.getOS)
    if ok and type(os_name) == "string" and #os_name > 0 then return os_name end
  end
  return (jit and type(jit.os) == "string") and jit.os or nil
end

function M.resolve_paths(mod_path, os_name)
  local base = trim_slash(mod_path)
  local os_key = os_name or detect_os() or ""
  local lib_name = nil
  if os_key == "OSX" or os_key == "OS X" then lib_name = "libbalatro_coach.dylib"
  elseif os_key == "Windows" then lib_name = "balatro_coach.dll"
  elseif os_key == "Linux" then lib_name = "libbalatro_coach.so"
  end
  local lib_path = lib_name and (base .. "/native/" .. lib_name) or nil
  local w_native = base .. "/native/balatro-coach-SP320M.onnx"
  local w_root = base .. "/balatro-coach-SP320M.onnx"
  local weights_path = file_exists(w_native) and w_native or (file_exists(w_root) and w_root or w_native)
  return lib_path, weights_path
end

function M.init(mod_path)
  available, thread, req_chan, res_chan, last_sent = false, nil, nil, nil, nil
  if not pcall(require, "ffi") then return false, "ffi unavailable" end
  if not (love and love.thread and love.thread.newThread and love.thread.getChannel) then
    return false, "love.thread unavailable"
  end
  if type(mod_path) ~= "string" or #mod_path == 0 then return false, "missing mod_path" end

  local lib_path, weights_path = M.resolve_paths(mod_path)
  if not lib_path or not file_exists(lib_path) then return false, "native library not found" end
  if not weights_path or not file_exists(weights_path) then return false, "onnx weights not found" end

  local worker_src = read_file(trim_slash(mod_path) .. "/native_worker.lua")
  if not worker_src then return false, "native_worker.lua not found" end

  local ok_start, th = pcall(function()
    local req, res = love.thread.getChannel(REQ_CHAN), love.thread.getChannel(RES_CHAN)
    req:clear(); res:clear()
    local t = love.thread.newThread(worker_src)
    t:start(lib_path, weights_path, REQ_CHAN, RES_CHAN)
    req_chan, res_chan = req, res
    return t
  end)
  if not ok_start or not th then
    req_chan, res_chan = nil, nil
    return false, tostring(th)
  end
  thread, available = th, true
  return true
end

function M.is_available()
  if available and thread and type(thread.getError) == "function" then
    local ok, err = pcall(thread.getError, thread)
    if ok and err then available = false end
  end
  return available
end

function M.submit(raw_json)
  if not M.is_available() or not req_chan or type(raw_json) ~= "string" or raw_json == last_sent then
    return false
  end
  req_chan:clear()
  req_chan:push(raw_json)
  last_sent = raw_json
  return true
end

function M.poll()
  if not M.is_available() or not res_chan then return nil end
  local latest = nil
  while true do
    local msg = res_chan:pop()
    if msg == nil then break end
    latest = msg
  end
  if latest and type(latest) == "string" and latest:find('"status":"error"', 1, true) then
    if thread and type(thread.isRunning) == "function" and not thread:isRunning() then
      available = false
    end
  end
  return latest
end

function M.shutdown()
  if req_chan and available then
    pcall(function() req_chan:clear(); req_chan:push("__quit__") end)
  end
  if thread and type(thread.wait) == "function" then pcall(thread.wait, thread) end
  available, thread, req_chan, res_chan, last_sent = false, nil, nil, nil, nil
end

return M
