import { useTranslation } from "react-i18next";
import { api } from "../lib/api";
import { catalogKeys, useCatalog } from "../lib/queries";
import { Shelf } from "../components/Card";
import { Empty, ErrorState, Skeleton, StaleNotice } from "../components/PageState";
import { PageTitle } from "../components/ui";

export default function Home() {
  const { t } = useTranslation();
  const { data, loading, error, stale, retry } = useCatalog(catalogKeys.home, api.home);
  return (
    <>
      <PageTitle>{t("home.title")}</PageTitle>
      {stale && <StaleNotice />}
      {loading && <Skeleton />}
      {error && <ErrorState error={error} retry={retry} />}
      {data?.length === 0 && <Empty text={t("home.empty")} />}
      {data?.map((shelf, i) => <Shelf key={i} title={shelf.title} items={shelf.items} />)}
    </>
  );
}
