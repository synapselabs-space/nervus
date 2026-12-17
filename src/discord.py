# Shows the connection in the user's Discord profile. Talks only to the Discord app on this PC,
# through its local pipe. Nothing happens while Discord is closed or the switch is off.
import ctypes as C
import json
import os
import struct
import time
import uuid

HANDSHAKE, FRAME, CLOSE, PING, PONG = range(5)


class Lost(OSError):
    pass


class Presence:
    def __init__(self, client_id, pipe=r'\\.\pipe\discord-ipc-%d'):
        self.client_id = client_id
        self.pipe = pipe
        self.file = None
        self.shown = None
        self.connected = False
        self.plain = False

    def update(self, activity):
        """Shows the activity, None removes it. Safe to call often, never raises for a missing Discord."""
        try:
            if activity is None:
                if self.file:
                    self._set(None)
                self.close()
                return
            if not self.file:
                self._connect()
            else:
                self._listen()
            if self.file and activity != self.shown:
                self._set(activity)
                self.shown = activity
        except (OSError, ValueError):
            self.close()

    def close(self):
        file, self.file = self.file, None
        self.shown = None
        self.connected = False
        if file:
            try:
                file.close()
            except OSError:
                pass

    def _connect(self):
        for i in range(10):
            try:
                self.file = open(self.pipe % i, 'r+b', buffering=0)
            except OSError:
                continue
            try:
                self._send(HANDSHAKE, {'v': 1, 'client_id': self.client_id})
                if self._reply().get('evt') == 'READY':
                    self.connected = True
                    return
            except (OSError, ValueError):
                pass
            self.close()

    def _set(self, activity):
        if activity and self.plain:
            activity = {k: v for k, v in activity.items() if k not in ('name', 'type', 'status_display_type')}
        nonce = str(uuid.uuid4())
        self._send(FRAME, {'cmd': 'SET_ACTIVITY', 'args': {'pid': os.getpid(), 'activity': activity}, 'nonce': nonce})
        answer = self._reply(nonce)
        if answer.get('evt') == 'ERROR':
            if activity and not self.plain:
                # Older Discord versions do not know the newer fields.
                self.plain = True
                return self._set(activity)
            raise Lost('rejected')

    def _send(self, op, obj):
        body = json.dumps(obj).encode()
        self.file.write(struct.pack('<II', op, len(body)) + body)

    def _waiting(self):
        import msvcrt
        size = C.c_uint32()
        ok = C.windll.kernel32.PeekNamedPipe(C.c_void_p(msvcrt.get_osfhandle(self.file.fileno())), None, 0, None, C.byref(size), None)
        if not ok:
            raise Lost('pipe closed')
        return size.value

    def _bytes(self, n, until):
        data = b''
        while len(data) < n:
            ready = self._waiting()
            if ready:
                data += self.file.read(min(ready, n - len(data)))
            elif time.monotonic() > until:
                raise Lost('timeout')
            else:
                time.sleep(.02)
        return data

    def _read(self, until):
        op, size = struct.unpack('<II', self._bytes(8, until))
        if size > 1 << 20:
            raise Lost('bad frame')
        obj = json.loads(self._bytes(size, until) or b'{}')
        if op == CLOSE:
            raise Lost('closed by Discord')
        if op == PING:
            self._send(PONG, obj)
        return obj if op == FRAME and isinstance(obj, dict) else None

    def _reply(self, nonce=None, seconds=3):
        until = time.monotonic() + seconds
        while True:
            obj = self._read(until)
            if obj is not None and (nonce is None or obj.get('nonce') == nonce):
                return obj

    def _listen(self):
        while self._waiting():
            self._read(time.monotonic() + 1)
