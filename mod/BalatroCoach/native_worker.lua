local lib_path, weights_path, req_chan_name, res_chan_name = ...

if not (love and love.thread) then
  pcall(require, "love.thread")
end

local req_chan = love and love.thread and love.thread.getChannel(req_chan_name)
local res_chan = love and love.thread and love.thread.getChannel(res_chan_name)

local function json_escape(s)
  return tostring(s or "unknown")
    :gsub("\\", "\\\\")
    :gsub('"', '\\"')
    :gsub("\n", "\\n")
    :gsub("\r", "\\r")
end

local function push_error(reason)
  if res_chan then
    res_chan:push('{"status":"error","reason":"' .. json_escape(reason) .. '"}')
  end
end

if not req_chan or not res_chan then
  return
end

local ok_ffi, ffi = pcall(require, "ffi")
if not ok_ffi or not ffi then
  push_error("ffi unavailable: " .. tostring(ffi))
  return
end

pcall(ffi.cdef, [[
void* balatro_coach_init(const char* weights_path);
char* balatro_coach_advise(void* handle, const char* request_json, uint32_t top_k);
void  balatro_coach_free_string(char* ptr);
void  balatro_coach_destroy(void* handle);
char* balatro_coach_last_error(void);
]])

local ok_lib, lib = pcall(ffi.load, lib_path)
if not ok_lib or not lib then
  push_error("ffi.load failed: " .. tostring(lib))
  return
end

local function take_string(ptr)
  if ptr == nil then return nil end
  local s = ffi.string(ptr)
  lib.balatro_coach_free_string(ptr)
  return s
end

local handle = lib.balatro_coach_init(weights_path)
if handle == nil then
  push_error("init failed: " .. tostring(take_string(lib.balatro_coach_last_error()) or "unknown"))
  return
end

while true do
  local req = req_chan:demand()
  if req == "__quit__" then break end

  -- Drain queued requests so we always score the newest snapshot.
  local quit = false
  while true do
    local newer = req_chan:pop()
    if newer == nil then break end
    if newer == "__quit__" then quit = true; break end
    req = newer
  end
  if quit then break end

  if type(req) == "string" then
    local out = take_string(lib.balatro_coach_advise(handle, req, 3))
    if out then
      res_chan:push(out)
    else
      push_error("advise failed: " .. tostring(take_string(lib.balatro_coach_last_error()) or "unknown"))
    end
  end
end

lib.balatro_coach_destroy(handle)
