import { rcp } from '@kit.RemoteCommunicationKit';

interface WireRequest {
  url: string;
  method: string;
  headers: rcp.RequestHeaders;
  body: string | null;
  timeoutSeconds?: number;
}

interface WireResponse {
  status: number;
  headers: Record<string, string>;
  body: string;
}

export class RemoteTransport {
  private session: rcp.Session = rcp.createSession();

  async send(request: string): Promise<string> {
    const message = JSON.parse(request) as WireRequest;
    const req = new rcp.Request(message.url, message.method, message.headers, message.body ?? undefined);
    if (message.timeoutSeconds !== undefined) {
      req.configuration = { transfer: { timeout: { transferMs: message.timeoutSeconds * 1000 } } };
    }
    let response: rcp.Response;
    try {
      response = await this.session.fetch(req);
    } catch (err) {
      throw new Error((err as Error).message);
    }
    const headers: Record<string, string> = {};
    for (const key of Object.keys(response.headers)) {
      const value = response.headers[key];
      if (typeof value === 'string') {
        headers[key] = value;
      } else if (Array.isArray(value)) {
        headers[key] = value.join(', ');
      }
    }
    const result: WireResponse = {
      status: response.statusCode,
      headers: headers,
      body: response.toString() ?? ''
    };
    return JSON.stringify(result);
  }

  close(): void {
    this.session.close();
  }
}
