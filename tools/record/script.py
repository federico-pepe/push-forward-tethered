"""The add-on for messages.txt. Sends the lines of lines.txt as they are and writes down what it gets."""
import json, sys

inp, out = sys.stdin.buffer, sys.stdout.buffer
lines = [bytes.fromhex(l) for l in open("lines.txt").read().split("\n")]
count = int(open("count.txt").read())
lines, answers = lines[:count], lines[count:]
got = {"to_child": [], "answers": []}
waiting = []


def send(b):
    out.write(b + b"\n")
    out.flush()


def read():
    raw = inp.readline()
    return raw.rstrip(b"\n").decode(), json.loads(raw)


def next_one():
    return waiting.pop(0) if waiting else read()


line = 0
draws = 0
while True:
    raw, env = next_one()
    method = env["method"]
    if method == "init":
        got["to_child"].append(raw)
        send(b'{"id":%d,"result":{}}' % env["id"])
    elif method == "handle" and line < count:
        send(lines[line])
        send(b'{"method":"log","params":{"message":"<<end>>"}}')
        send(b'{"id":99999,"method":"send_clock"}')
        line += 1
        answered = []
        while True:
            r, e = read()
            if "method" in e:
                waiting.append((r, e))
            elif e["id"] == 99999:
                break
            else:
                answered.append(r)
        got["answers"].append(answered)
    elif method == "handle":
        got["to_child"].append(raw)
    elif method == "draw":
        if draws == 0:
            got["to_child"].append(raw)
        if draws < count:
            send(b'{"id":%d,"result":{}}' % env["id"])
        else:
            send(answers[draws - count].replace(b"ID", str(env["id"]).encode()))
        draws += 1
    elif method == "close":
        got["to_child"].append(raw)
        json.dump(got, open("got.json", "w"))
        send(b'{"id":%d,"result":{}}' % env["id"])
        break
