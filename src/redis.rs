use redis::{AsyncTypedCommands, Client, ExpireOption, RedisResult};
pub struct RedisModule {
    client: redis::aio::MultiplexedConnection,
}

impl RedisModule {
    /// Equivalent to your static init()
    pub async fn new(connection_str: &str) -> RedisResult<Self> {
        let client = Client::open(connection_str)?;
        let con = client.get_multiplexed_async_connection().await?;

        Ok(Self { client: con })
    }

    pub async fn hget(&mut self, key: &str, field: &str) -> RedisResult<Option<String>> {
        self.client.hget(key, field).await
    }

    pub async fn hset(&mut self, key: &str, field: &str, value: &str) -> RedisResult<()> {
        // We can use a pipeline or run them sequentially
        self.client.hset(key, field, value).await?;
        self.client
            .hexpire(key, 3, ExpireOption::NONE, field)
            .await?;
        Ok(())
    }

    pub async fn clear(&mut self) -> RedisResult<()> {
        let _: () = redis::cmd("FLUSHALL").query_async(&mut self.client).await?;
        Ok(())
    }
}
