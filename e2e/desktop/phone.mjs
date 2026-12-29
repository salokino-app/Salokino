// A scripted phone: pins the certificate fingerprint shown on the TV, pairs
// with the code and calls the remote API, as the Android app does.
import { createHash } from 'node:crypto';
import { request } from 'node:https';

export function phone({ port, fingerprint }) {
  let token;
  function send(method, path, body, type = 'application/json') {
    return new Promise((resolve, reject) => {
      const req = request({
        host: '127.0.0.1',
        port,
        path: `/api/v1${path}`,
        method,
        // The certificate is self-signed: the pin below is the check.
        rejectUnauthorized: false,
        agent: false,
      });
      req.on('error', reject);
      req.on('socket', socket =>
        socket.once('secureConnect', () => {
          const seen = createHash('sha256')
            .update(socket.getPeerCertificate().raw)
            .digest('hex');
          if (seen !== fingerprint.toLowerCase()) {
            req.destroy(new Error(`Another certificate: ${seen}`));
            return;
          }
          if (token) req.setHeader('authorization', `Bearer ${token}`);
          if (body) req.setHeader('content-type', type);
          req.end(Buffer.isBuffer(body) ? body : body && JSON.stringify(body));
        }),
      );
      req.on('response', response => {
        let data = '';
        response.on('data', chunk => (data += chunk));
        response.on('end', () =>
          resolve({
            status: response.statusCode,
            body: data ? JSON.parse(data) : null,
          }),
        );
      });
    });
  }
  return {
    async pair(code, name = 'Scripted phone') {
      const answer = await send('POST', '/pair', {
        name,
        platform: 'android',
        code,
      });
      if (answer.status === 201) token = answer.body.device_token;
      return answer;
    },
    get: path => send('GET', path),
    post: (path, body) => send('POST', path, body),
    put: (path, body) => send('PUT', path, body),
    /** Sends a song to the TV, as "Send to TV" does. */
    upload(filename, contentType, bytes) {
      const boundary = 'salokino-journey';
      const body = Buffer.concat([
        Buffer.from(
          `--${boundary}\r\nContent-Disposition: form-data; name="file"; ` +
            `filename="${filename}"\r\nContent-Type: ${contentType}\r\n\r\n`,
        ),
        bytes,
        Buffer.from(`\r\n--${boundary}--\r\n`),
      ]);
      const type = `multipart/form-data; boundary=${boundary}`;
      return send('POST', '/share/song', body, type);
    },
  };
}
