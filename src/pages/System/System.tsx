import { Page, PageHeader, Tabs } from "../../components";
import Audit from "./Audit";
import Backups from "./Backups";
import ProfileTab from "./ProfileTab";
import Updates from "./Updates";
import Users from "./Users";
import Verify from "./Verify";
import { TABS, useSystem } from "./useSystem";

export default function System() {
  const model = useSystem();

  return (
    <Page>
      <PageHeader title="Sistema" actions={<Tabs items={TABS} value={model.tab} onChange={model.setTab} />} />
      {model.tab === "verify" && <Verify />}
      {model.tab === "users" && <Users />}
      {model.tab === "backups" && <Backups />}
      {model.tab === "profile" && <ProfileTab />}
      {model.tab === "updates" && <Updates />}
      {model.tab === "audit" && <Audit />}
    </Page>
  );
}
