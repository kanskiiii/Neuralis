// How much of the collection lies above each document becomes its shadow.
import { shade } from './field'
self.onmessage = (e: MessageEvent) => {
  const light = shade(e.data.pos, e.data.skip, e.data.res)
  ;(self as any).postMessage({ job: e.data.job, light }, [light.buffer])
}
