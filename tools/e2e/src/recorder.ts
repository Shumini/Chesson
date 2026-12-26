// Stands between the app and the internet: notes every site that the app asks for, and lets nothing through.
import { createServer } from 'node:http';
import type { AddressInfo } from 'node:net';

export class Recorder {
	/** Sites with their ports, such as `lichess.org:443`, one for each time. */
	readonly asked: string[] = [];
	readonly #server = createServer((request, response) => {
		this.asked.push(request.url ?? '');
		response.writeHead(502).end();
	});

	/** Starts to listen, and says at which address. */
	async start(): Promise<string> {
		this.#server.on('connect', (request, socket) => {
			this.asked.push(request.url ?? '');
			socket.on('error', () => {});
			socket.end('HTTP/1.1 502 Bad Gateway\r\n\r\n');
		});
		await new Promise<void>((resolve) => this.#server.listen(0, '127.0.0.1', resolve));
		return `http://127.0.0.1:${(this.#server.address() as AddressInfo).port}`;
	}

	stop(): void {
		this.#server.close();
		this.#server.closeAllConnections();
	}
}
