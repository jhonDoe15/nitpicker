import net from 'node:net';

net.createServer(function s(s) { s.on('error', fail); }).on('error', fail).listen(1);

function handler(handler) {
  handler.on('error', fail);
}
net.createServer(handler).on('error', fail).listen(2);

net.createServer(function t(t) { t.write('a'); }).on('error', fail).listen(3);

net.createServer((plain) => { plain.write('a'); }).on('error', fail).listen(4);

net.createServer(function (this: net.Server, own) { own.on('error', fail); }).on('error', fail).listen(5);

net.createServer(function (this: net.Server, late) { late.write('a'); }).on('error', fail).listen(6);

net.createServer(function (this: net.Server) { this.close(); }).on('error', fail).listen(7);
