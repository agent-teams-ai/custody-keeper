# Disposable qualification image. BASE_IMAGE is an observed immutable digest,
# retained by the runner; this is not the unselected production image tuple.
ARG BASE_IMAGE
FROM ${BASE_IMAGE}
COPY tini TINI-LICENSE custody-init-fixture native-init-tests /fixture/
ENV NATIVE_INIT_TINI=/fixture/tini NATIVE_INIT_BINARY=/fixture/custody-init-fixture
USER 65532:65532
ENTRYPOINT ["/fixture/tini", "--", "/fixture/native-init-tests", "--test-threads=1", "--nocapture"]
