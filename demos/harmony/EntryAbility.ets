import { UIAbility, Want } from '@kit.AbilityKit';
import { hilog } from '@kit.PerformanceAnalysisKit';
import { smoke } from '../Smoke';

export default class EntryAbility extends UIAbility {
  onCreate(want: Want): void {
    smoke(want.uri ?? '', this.context.cacheDir + '/yingjian-smoke').then(() => {
      hilog.info(0x0000, 'YingjianCore', 'YJ_SMOKE_OK');
    }).catch((error: Error) => {
      hilog.error(0x0000, 'YingjianCore', 'YJ_SMOKE_FAILED %{public}s', error.message);
    });
  }
}
